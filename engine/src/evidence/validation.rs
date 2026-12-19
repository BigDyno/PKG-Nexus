//! Only receiver facts determine the meaning of a progress sample.
use super::{Sample, State, Value, number, task_matches};

impl State {
    pub(super) fn validate_observation(&mut self, v: &Value, sample: &mut Sample) {
        let task = &mut self.native;
        if task.task.is_none_or(|id| !task_matches(v, id)) {
            task.reject("task_identity_conflict");
        }
        let (Some(n), Some(total)) = (sample.received, sample.length) else {
            task.reject("missing_receiver_counters");
            return;
        };
        if v["status"] != "success" || !Sample::agrees(v, "error", 0) {
            task.reject("unexpected_receiver_error");
        }
        if !sample.aliases_agree(v) {
            task.reject("counter_disagreement");
        }

        if let Some(raw) = v.get("progress_percent") {
            let percent = raw.as_f64().or_else(|| number(raw).map(|n| n as f64));
            if !percent.is_some_and(|p| {
                (0.0..=100.0).contains(&p)
                    && if total == 0 {
                        p == 0.0
                    } else {
                        (p == 100.0) == (n == total)
                    }
            }) {
                task.reject("contradictory_percentage");
            }
        }
        // Preliminary counts may refer to a patch header. Lock coordinates
        // on the first positive total, never on a speculative HTTP request.
        if total == 0 {
            if task.established
                || self.last.received.is_some_and(|prev| n < prev)
                || n > self.size - task.extent
            {
                task.reject("invalid_initialization");
            }
            return;
        }
        if !task.established && total == self.size {
            task.extent = self.size;
        }
        if !task.established && total != task.extent {
            task.reject("receiver_byte_mismatch");
            return;
        }
        let reset = task.observe(n, total);
        if n > total {
            task.reject("receiver_byte_mismatch");
        }
        if task.established && !reset && self.last.received.is_some_and(|last| n < last) {
            self.regressions += 1;
            task.reject("progress_regression");
        }
        task.established = true;
        sample.complete = n == total;
        if sample.complete
            && (v.get("num_total").is_some_and(|v| number(v) != Some(1))
                || v.get("num_index")
                    .is_some_and(|v| !matches!(number(v), Some(0 | 1))))
        {
            task.reject("unexpected_item_count");
        }
    }
}
