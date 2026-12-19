//! Per-attempt receiver observations and independent HTTP coverage.
mod coverage;
mod resume;
mod validation;
use crate::{
    Report,
    rpi::{Progress, number},
};
pub(crate) use coverage::{Connection, Span};
use serde_json::Value;
use std::{
    fmt::Write,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

const FIELDS: [&str; 16] = [
    "transferred",
    "transferred_total",
    "transferred_bytes",
    "length",
    "length_total",
    "total",
    "total_size",
    "progress_percent",
    "bits",
    "error",
    "num_index",
    "num_total",
    "preparing_percent",
    "local_copy_percent",
    "rest_sec",
    "rest_sec_total",
];

#[derive(Clone, Default)]
struct Sample {
    complete: bool,
    text: String,
    received: Option<u64>,
    length: Option<u64>,
    bits: Option<u64>,
}

pub(crate) fn task_matches(v: &Value, id: u64) -> bool {
    (v.get("task_id").is_none() && v.get("task_id_hex").is_none())
        || Sample::agrees(v, "task_id", id)
}

impl Sample {
    fn agrees(v: &Value, name: &str, n: u64) -> bool {
        number(&v[name]) == Some(n)
            && v.get(format!("{name}_hex")).is_none_or(|hex| {
                hex.as_str().and_then(|s| {
                    u64::from_str_radix(
                        s.strip_prefix("0x")
                            .or_else(|| s.strip_prefix("0X"))
                            .unwrap_or(s),
                        16,
                    )
                    .ok()
                }) == Some(n)
            })
    }

    // Use the same counter precedence as displayed progress. Missing aliases are fine,
    // but a supplied alias or hex representation must agree.
    fn aliases_agree(&self, v: &Value) -> bool {
        FIELDS[..7].iter().enumerate().all(|(i, name)| {
            if v.get(*name).is_none() && v.get(format!("{name}_hex")).is_none() {
                return true;
            }
            (if i < 3 { self.received } else { self.length })
                .is_some_and(|n| Self::agrees(v, name, n))
        })
    }

    fn capture(v: &Value, diagnostics: bool) -> Self {
        let (received, length) = Progress::counters(v);
        let mut s = Self {
            received,
            length,
            bits: number(&v["bits"]),
            ..Self::default()
        };
        if !diagnostics {
            return s;
        }
        for key in FIELDS {
            let Some(value) = v.get(key) else { continue };
            let n = number(value);
            // Re-encode known numeric fields only. Never format untrusted text.
            if let Some(n) = n {
                let _ = write!(s.text, " {key}={n}");
            } else if let Some(n) = value
                .as_i64()
                .or_else(|| value.as_str()?.trim().parse().ok())
            {
                let _ = write!(s.text, " {key}={n}");
            } else if let Some(n) = value.as_f64() {
                let _ = write!(s.text, " {key}={n:e}");
            } else {
                let _ = write!(s.text, " {key}=?");
            }
        }
        s
    }
}
#[derive(Default)]
struct State {
    diagnostics: bool,
    native: resume::Native,
    size: u64,
    http: coverage::Coverage,
    bytes: Option<Arc<AtomicU64>>,
    polls: u64,
    regressions: u64,
    transitions: Vec<String>,
    last: Sample,
    first: Option<Sample>,
    second: Option<Sample>,
    drain: &'static str,
}

/// One collector per attempt. The default is disabled.
#[derive(Clone, Default)]
pub struct Evidence(Option<Arc<Mutex<State>>>);

impl Evidence {
    pub(crate) fn begin_transfer(&mut self, size: u64, offset: u64) {
        let diagnostics = self.enabled();
        if !diagnostics {
            *self = Self::new(size);
        }
        self.update(|s| {
            if s.size != size
                || offset >= size
                || s.bytes.is_some()
                || s.polls != 0
                || s.native.extent != 0
            {
                s.native.reject("invalid_accounting_session");
                return;
            }
            s.diagnostics = diagnostics;
            s.native.extent = size - offset;
        });
    }

    pub(crate) fn verified_complete(&self) -> bool {
        let mut allowed = false;
        self.update(|s| allowed = s.completion_veto().is_none());
        allowed
    }

    pub fn new(size: u64) -> Self {
        Self(Some(Arc::new(Mutex::new(State {
            size,
            diagnostics: true,
            drain: "not_started",
            ..State::default()
        }))))
    }
    pub(crate) fn enabled(&self) -> bool {
        self.0.is_some()
    }
    fn update(&self, f: impl FnOnce(&mut State)) {
        if let Some(inner) = &self.0
            && let Ok(mut state) = inner.lock()
        {
            f(&mut state)
        }
    }
    pub(crate) fn bind(&self, bytes: Arc<AtomicU64>) {
        self.update(|s| {
            if s.bytes.is_some() {
                s.native.reject("invalid_accounting_session");
            }
            s.bytes = Some(bytes);
        })
    }
    pub(crate) fn poll(&self, v: &Value) {
        self.update(|s| {
            let mut next = Sample::capture(v, s.diagnostics);
            if s.native.extent != 0 {
                s.validate_observation(v, &mut next);
            }
            s.polls = s.polls.saturating_add(1);
            if s.diagnostics
                && (s.polls == 1 || s.last.bits != next.bits || s.last.length != next.length)
            {
                if s.transitions.len() == 5 {
                    s.transitions.remove(1);
                }
                let produced = s.bytes.as_ref().map_or(0, |n| n.load(Ordering::Relaxed));
                s.transitions
                    .push(format!("#{} http={produced}{}", s.polls, next.text));
            }
            s.last = next;
        });
    }
    pub(crate) fn terminal(&self) {
        self.update(|s| {
            s.first = Some(s.last.clone());
            s.second = None;
        })
    }
    pub(crate) fn confirmation(&self, before: u64, p: Option<Progress>) {
        self.update(|s| {
            if s.polls > before {
                s.second = Some(s.last.clone());
            }
            match p {
                None => s.native.reject("confirmation_unavailable"),
                Some(p) if p.percent < 100.0 => s.native.reject("confirmation_regressed"),
                _ => {}
            }
        })
    }
    pub(crate) fn polls(&self) -> u64 {
        let mut count = 0;
        self.update(|s| count = s.polls);
        count
    }
    pub(crate) fn drain(&self, outcome: &'static str) {
        self.update(|s| s.drain = outcome)
    }

    pub fn summary(&self, automatic: bool, report: Option<Report>) -> String {
        let mut out = String::new();
        self.update(|s| {
            let bytes = s.bytes.as_ref().map_or(0, |n| n.load(Ordering::Relaxed));
            let mut reasons = Vec::new();
            if !automatic {
                reasons.push("manual_mode")
            }
            if let Some(r) = report {
                if automatic && s.bytes.is_some() && r.served < s.size {
                    reasons.push("insufficient_http_bytes")
                }
                if r.not_found != 0 {
                    reasons.push("callback_404")
                }
                if s.drain == "failed" {
                    reasons.push("drain_failure")
                }
                if r.fault.is_some() {
                    reasons.push("transfer_fault")
                }
                if s.native.extent == 0 && !r.advance && reasons.is_empty() {
                    reasons.push("no_verified_pair")
                }
                let _ = write!(
                    out,
                    "expected={} stage={:?} fault={:?} drain={} engine={}",
                    s.size, r.stage, r.fault, s.drain, r.advance
                );
                if s.native.extent == 0 || !reasons.is_empty() {
                    let _ = write!(out, " reasons={reasons:?}");
                }
            } else {
                let _ = write!(
                    out,
                    "expected={} drain={} engine=interrupted",
                    s.size, s.drain
                );
            }
            s.describe_decision(&mut out, automatic, report, &reasons);
            let _ = write!(
                out,
                "\n  {}\n  polls={} regressions={} transitions={}",
                s.http.summary(s.size, bytes),
                s.polls,
                s.regressions,
                s.transitions.join("\n    ")
            );
            for (name, sample) in [
                ("terminal", s.first.as_ref()),
                ("confirmation", s.second.as_ref()),
            ] {
                let _ = write!(
                    out,
                    "\n  {name}:{}",
                    sample.map_or(" unavailable", |x| x.text.as_str())
                );
            }
            if s.polls > 0 && (s.first.is_none() || s.native.veto == Some("confirmation_regressed"))
            {
                let _ = write!(out, "\n  last:{}", s.last.text);
            }
        });
        out
    }
}

impl State {
    // The same verdict drives the final automatic gate and the diagnostic.
    // A displayed percentage or a clean listener alone has no authority.
    fn completion_veto(&self) -> Option<&'static str> {
        if self.native.veto.is_some() {
            return self.native.veto;
        }
        if self.native.task.is_none() {
            return Some("missing_task");
        }
        if self.native.frozen.is_some() {
            return Some("still_paused");
        }
        if !self.first.as_ref().is_some_and(|p| p.complete)
            || !self.second.as_ref().is_some_and(|p| p.complete)
        {
            return Some("unconfirmed_terminal_state");
        }
        self.http.verify(self.size).err()
    }

    fn describe_decision(
        &self,
        out: &mut String,
        automatic: bool,
        report: Option<Report>,
        reasons: &[&str],
    ) {
        self.native.describe(out, &self.last);
        if self.native.extent == 0 {
            return;
        }
        let offset = self.size - self.native.extent;
        let veto = if !automatic {
            "manual_mode"
        } else if report.is_some_and(|r| r.advance) {
            "none"
        } else if report.is_some_and(|r| matches!(r.fault, Some(crate::Fault::ConsoleError(_)))) {
            "unexpected_receiver_error"
        } else if self.drain == "failed" {
            "drain_failure"
        } else if report.is_some_and(|r| r.fault.is_some()) {
            "transfer_fault"
        } else {
            self.completion_veto().unwrap_or_else(|| {
                if report.is_some() {
                    reasons.first().copied().unwrap_or("session_ineligible")
                } else {
                    "none"
                }
            })
        };
        let kind = if offset == 0 { "full_file" } else { "patch" };
        let _ = write!(
            out,
            "\n  {kind} offset={offset} image={} tracking={} inconsistent={} coverage={} accepted={} first_veto={veto}",
            self.size - offset,
            self.polls > 0,
            self.native.veto.is_some(),
            self.http.verify(self.size).is_ok(),
            veto == "none",
        );
    }
}
