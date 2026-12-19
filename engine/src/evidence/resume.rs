//! Live task coordinates. A new total identifies a candidate segment, never
//! proof of receipt. Coverage verifies it independently of poll/GET order.
use super::{Evidence, Progress, Sample, Value, coverage::Coverage};
use std::fmt::Write;

#[derive(Default)]
pub(super) struct Native {
    extent: u64,
    pub(super) task: Option<u64>,
    active: bool,
    pub(super) veto: Option<&'static str>,
    pub(super) frozen: Option<u64>,
    pending: Option<u64>,
    pub(super) base: u64,
    pub(super) cycles: u64,
    rebases: u64,
}

impl Native {
    pub(super) fn reject(&mut self, reason: &'static str) {
        self.veto.get_or_insert(reason);
    }

    pub(super) fn observe(&mut self, v: &Value, sample: &Sample, http: &mut Coverage) -> bool {
        if self.task.is_some_and(|id| !super::task_matches(v, id)) {
            self.reject("task_identity_conflict");
        }
        if !self.active {
            return false;
        }
        let (Some(n), Some(length)) = (sample.counters[1], sample.counters[4]) else {
            self.reject("missing_receiver_counters");
            return false;
        };
        if length == self.extent - self.base {
            let pos = self.base.checked_add(n);
            if self.frozen.is_some() && pos != self.frozen {
                self.reject("movement_while_paused")
            }
            // Repeated echoes are harmless. Once cumulative progress advances
            // a later reset needs a new acknowledged pause and resume.
            if pos != self.pending {
                self.pending = None
            }
            return false;
        }
        let Some(floor) = self.pending.take() else {
            self.reject("unexpected_total_change");
            return false;
        };
        let Some(candidate) = self
            .extent
            .checked_sub(length)
            .filter(|&c| c >= floor && c > self.base && length > 0 && n <= length)
        else {
            self.reject("invalid_remainder");
            return false;
        };
        self.base = candidate;
        self.rebases += 1;
        http.rebased(candidate);
        true
    }

    pub(super) fn describe(&self, out: &mut String, last: &Sample) {
        if self.active {
            let logical = last.counters[1].and_then(|n| self.base.checked_add(n));
            let _ = write!(
                out,
                "\n  native resumes={} rebases={} image_base={} raw={:?}/{:?} logical={logical:?}/{}",
                self.cycles,
                self.rebases,
                self.base,
                last.counters[1],
                last.counters[4],
                self.extent
            );
        }
    }
}

impl Evidence {
    pub(crate) fn native_transfer(&mut self, size: u64, offset: Option<u64>) {
        if !self.enabled() {
            *self = Self::new(size)
        }
        self.update(|s| {
            s.native.extent = size - offset.unwrap_or(0);
            s.http.boundary = Some(offset.unwrap_or(0));
        });
    }

    pub(crate) fn expect_task(&self, id: u64) {
        self.update(|s| {
            if id == 0 || s.native.task.replace(id).is_some() {
                s.native.reject("task_identity_conflict")
            }
        });
    }

    pub(crate) fn pause_requested(&self) {
        self.update(|s| {
            if s.native.extent != 0 {
                s.native.active = true;
                s.native.pending = None;
                s.http.begin_pause();
            }
        });
    }

    pub(crate) fn pause_failed(&self) {
        self.update(|s| s.http.abort_pause())
    }

    pub(crate) fn paused(&self, p: Progress) {
        self.update(|s| {
            let c = &mut s.native;
            c.frozen = p.received;
            if p.total != Some(c.extent) || p.received.is_none_or(|n| n >= c.extent) {
                c.reject("invalid_pause_observation");
            }
        });
    }

    pub(crate) fn resume_requested(&self) {
        self.update(|s| {
            if let Some(at) = s.native.frozen {
                s.http.begin_resume(at)
            }
        });
    }

    pub(crate) fn resume_result(&self, ok: bool) {
        self.update(|s| {
            let c = &mut s.native;
            if ok && c.frozen.is_some() {
                c.cycles += 1;
                c.pending = c.frozen.take();
            } else {
                c.reject("unconfirmed_resume")
            }
        });
    }

    pub(crate) fn native_poll_failed(&self) {
        self.update(|s| {
            if s.native.extent != 0 {
                s.native.reject("progress_unavailable")
            }
        });
    }

    pub(crate) fn unresolved_control(&self) {
        self.update(|s| s.native.reject("unresolved_control"));
    }

    pub(crate) fn logical_progress(&self, mut p: Progress) -> Progress {
        self.update(|s| {
            let c = &s.native;
            if c.base != 0
                && p.total == Some(c.extent - c.base)
                && let Some(n) = p
                    .received
                    .and_then(|n| n.checked_add(c.base))
                    .filter(|&n| n <= c.extent)
            {
                p.received = Some(n);
                p.total = Some(c.extent);
                p.percent = 100.0 * n as f64 / c.extent as f64;
            }
        });
        p
    }

    pub(crate) fn native_clean(&self) -> bool {
        let mut ok = !self.enabled();
        self.update(|s| {
            let c = &s.native;
            ok = c.veto.is_none() && (!c.active || c.task.is_some());
        });
        ok
    }
}
