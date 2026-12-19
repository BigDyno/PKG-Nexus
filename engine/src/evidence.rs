//! Per-attempt observations. Confirmed RawBlue 3.58 sessions use coverage for advancement.
mod coverage;
mod resume;
mod validation;
use crate::{
    Report,
    rpi::{Progress, number},
};
pub(crate) use coverage::{Connection, Dispatch};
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
    complete_image: bool,
    text: String,
    counters: [Option<u64>; 7],
    bits: Option<u64>,
    phase: [Option<u64>; 2],
    percent: Option<u64>,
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

    // The total pair is authoritative. Missing duplicate fields are fine,
    // but a supplied alias or hex representation must agree.
    fn aliases_agree(&self, v: &Value) -> bool {
        FIELDS[..7].iter().enumerate().all(|(i, name)| {
            if !matches!(i, 1 | 4)
                && v.get(*name).is_none()
                && v.get(format!("{name}_hex")).is_none()
            {
                return true;
            }
            self.counters[if i < 3 { 1 } else { 4 }].is_some_and(|n| Self::agrees(v, name, n))
        })
    }

    fn image_matches(&self, v: &Value, image: u64) -> bool {
        self.counters[1] == Some(image)
            && self.counters[4] == Some(image)
            && self.aliases_agree(v)
            && [
                "progress_percent",
                "preparing_percent",
                "local_copy_percent",
            ]
            .iter()
            .all(|name| number(&v[*name]) == Some(100))
            && ["num_index", "num_total"]
                .iter()
                .all(|name| number(&v[*name]) == Some(1))
            && ["error", "rest_sec", "rest_sec_total"]
                .iter()
                .all(|name| number(&v[*name]) == Some(0))
            && number(&v["bits"]).is_some_and(|n| Self::agrees(v, "bits", n))
    }

    fn capture(v: &Value) -> Self {
        let mut s = Self {
            phase: [number(&v["num_index"]), number(&v["num_total"])],
            percent: number(&v["progress_percent"]),
            ..Self::default()
        };
        for (i, key) in FIELDS.iter().enumerate() {
            let Some(value) = v.get(key) else { continue };
            let n = number(value);
            if i < 7 {
                s.counters[i] = n
            }
            if *key == "bits" {
                s.bits = n
            }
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

    fn transition(&self, poll: u64, produced: u64) -> String {
        let mut text = format!("#{poll} http={produced}");
        for (key, value) in FIELDS.iter().zip(self.counters).chain(
            ["progress_percent", "bits", "num_index", "num_total"]
                .iter()
                .zip([self.percent, self.bits, self.phase[0], self.phase[1]]),
        ) {
            if let Some(value) = value {
                let _ = write!(text, " {key}={value}");
            }
        }
        text
    }
}

#[derive(Default)]
struct State {
    native: resume::Native,
    validation: validation::Validation,
    timing: bool,
    receiver_error: bool,
    regression: bool,
    tracking_patch: bool,
    inconsistent: bool,
    size: u64,
    http: coverage::Coverage,
    bytes: Option<Arc<AtomicU64>>,
    polls: u64,
    changes: u64,
    regressions: u64,
    transitions: Vec<String>,
    last: Sample,
    first: Option<Sample>,
    second: Option<Sample>,
    reasons: Vec<&'static str>,
    drain: &'static str,
}

/// One collector per attempt. The default is disabled.
#[derive(Clone, Default)]
pub struct Evidence(Option<Arc<Mutex<State>>>);

impl Evidence {
    // A new listener needs its own accounting even with protocol logging off.
    pub(crate) fn track_patch(&mut self, size: u64, offset: u64) -> bool {
        if !self.enabled() {
            *self = Self::new(size)
        }
        let mut armed = false;
        self.update(|s| {
            if s.size == size
                && offset < size
                && s.bytes.is_none()
                && s.polls == 0
                && s.http.boundary.is_none()
            {
                s.http.boundary = Some(offset);
                armed = true;
            }
        });
        armed
    }

    pub(crate) fn verified_complete(&self, bytes: u64) -> bool {
        let mut allowed = false;
        self.update(|s| allowed = s.completion_veto(bytes).is_none());
        allowed
    }

    pub fn new(size: u64) -> Self {
        Self(Some(Arc::new(Mutex::new(State {
            size,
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
            s.inconsistent |= s.bytes.is_some();
            s.bytes = Some(bytes);
        })
    }
    pub(crate) fn poll(&self, v: &Value) {
        self.update(|s| {
            let mut next = Sample::capture(v);
            let reset = s.native.observe(v, &next, &mut s.http);
            let mut skip = reset;
            if let Some(offset) = s.http.boundary {
                let image = s.size - offset - s.native.base;
                next.complete_image = next.image_matches(v, image);
                skip |= s.validate_observation(v, &next, image);
                s.receiver_error |= number(&v["error"]) != Some(0);
                s.regression |=
                    !reset && s.last.percent.zip(next.percent).is_some_and(|(a, b)| b < a);
                s.inconsistent |=
                    next.phase != [Some(1), Some(1)] || s.receiver_error || s.regression;
            }
            s.polls = s.polls.saturating_add(1);
            let old = &s.last;
            // Retain raw diagnostics. A new segment is the only sanctioned
            // reset after initialization, and still needs HTTP corroboration.
            let regression = !skip
                && (0..3).any(|i| {
                    old.counters[i]
                        .zip(next.counters[i])
                        .is_some_and(|(a, b)| b < a)
                });
            if s.http.boundary.is_some() {
                if s.receiver_error {
                    s.native.reject("unexpected_receiver_error")
                } else if regression || s.regression {
                    s.native.reject("progress_regression")
                } else if s.inconsistent {
                    s.native.reject("counter_disagreement")
                }
            }
            let changed = old.counters[3..] != next.counters[3..]
                || old.bits != next.bits
                || old.phase != next.phase
                || old
                    .percent
                    .zip(next.percent)
                    .is_some_and(|(a, b)| b < a || a / 25 != b / 25);
            if old.counters != next.counters {
                s.changes = s.changes.saturating_add(1);
            }
            if regression {
                s.regressions = s.regressions.saturating_add(1)
            }
            if s.polls == 1 || changed || regression {
                if s.transitions.len() == 5 {
                    s.transitions.remove(1);
                }
                let produced = s.bytes.as_ref().map_or(0, |n| n.load(Ordering::Relaxed));
                s.transitions.push(next.transition(s.polls, produced));
            }
            s.last = next;
        });
    }
    pub(crate) fn terminal(&self, p: Progress) {
        self.update(|s| {
            s.first = Some(s.last.clone());
            s.second = None;
            s.reasons.clear();
            s.compare(p);
        })
    }
    pub(crate) fn transitional_pair(&self, before: u64) -> bool {
        let mut retry = false;
        self.update(|s| {
            retry = s.polls > before
                && !s.inconsistent
                && s.regressions == 0
                && s.first.as_ref().is_some_and(|p| {
                    p.complete_image && s.last.complete_image && s.needs_confirmation(p, &s.last)
                })
        });
        retry
    }
    pub(crate) fn confirmation(&self, before: u64, p: Option<Progress>) {
        self.update(|s| {
            if s.polls > before {
                s.second = Some(s.last.clone())
            }
            if let Some(p) = p
                && p.percent == 100.0
            {
                s.compare(p)
            } else if p.is_some() {
                s.regression = true;
                s.inconsistent = true;
                s.reasons.clear();
                s.reasons.push("confirmation_regressed");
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
            let mut reasons = s.reasons.clone();
            if !automatic {
                reasons = vec!["manual_mode"]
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
                if s.http.boundary.is_none() && !r.advance && reasons.is_empty() {
                    reasons.push("no_verified_pair")
                }
                let _ = write!(
                    out,
                    "expected={} stage={:?} fault={:?} drain={} engine={}",
                    s.size, r.stage, r.fault, s.drain, r.advance
                );
                if s.http.boundary.is_none() {
                    let _ = write!(out, " reasons={reasons:?}");
                }
            } else {
                let _ = write!(
                    out,
                    "expected={} drain={} engine=interrupted",
                    s.size, s.drain
                );
            }
            s.describe_decision(&mut out, bytes, automatic, report, &reasons);
            let _ = write!(
                out,
                "\n  {}\n  polls={} counter_changes={} regressions={} transitions={}",
                s.http.summary(s.size, bytes),
                s.polls,
                s.changes,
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
            if s.polls > 0 && (s.first.is_none() || s.reasons.contains(&"confirmation_regressed")) {
                let _ = write!(out, "\n  last:{}", s.last.text);
            }
        });
        out
    }
}

impl State {
    // The same verdict drives the final automatic gate and the diagnostic.
    // A displayed percentage or a clean listener alone has no authority.
    fn completion_veto(&self, bytes: u64) -> Option<&'static str> {
        if self.native.veto.is_some() {
            return self.native.veto;
        }
        if self.inconsistent || self.regressions != 0 {
            return Some("counter_disagreement");
        }
        if self.native.task.is_none() {
            return Some("missing_task");
        }
        if let Some(reason) = self.validation.activity_veto(bytes) {
            return Some(reason);
        }
        if !self.tracking_patch {
            return Some("missing_tracking");
        }
        if let Err(reason) = self.http.verify(self.size, bytes) {
            return Some(reason);
        }
        (!self.confirmed_pair()).then_some("unconfirmed_terminal_state")
    }

    fn describe_decision(
        &self,
        out: &mut String,
        bytes: u64,
        automatic: bool,
        report: Option<Report>,
        reasons: &[&str],
    ) {
        self.native.describe(out, &self.last);
        let Some(offset) = self.http.boundary else {
            return;
        };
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
            self.completion_veto(bytes).unwrap_or_else(|| {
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
            "\n  {kind} offset={offset} image={} tracking={} inconsistent={} coverage={} accepted={} first_veto={veto} transitional_seen={}",
            self.size - offset,
            self.tracking_patch,
            self.inconsistent,
            self.http.verify(self.size, bytes).is_ok(),
            veto == "none",
            self.timing
        );
    }

    fn confirmed_pair(&self) -> bool {
        let (Some(a), Some(b)) = (&self.first, &self.second) else {
            return false;
        };
        a.complete_image && b.complete_image && self.confirmed_states(a, b)
    }

    fn compare(&mut self, p: Progress) {
        for n in [p.received, p.total] {
            let why = match n {
                None => "missing_receiver_counters",
                Some(n) if n != self.size - self.http.boundary.unwrap_or(0) => {
                    "receiver_byte_mismatch"
                }
                _ => continue,
            };
            if !self.reasons.contains(&why) {
                self.reasons.push(why)
            }
        }
    }
}
