//! RawBlue 3.58 completion. No masks or inferred BGFT bit meanings.
use super::{Ordering, Sample, State, Value, number};

#[derive(Default)]
pub(super) struct Validation {
    complete_polls: u8,
    in_progress: Option<u64>,
    terminal_bytes: Option<u64>,
    reverted: bool,
    established: bool,
}

impl Validation {
    pub(super) fn activity_veto(&self, bytes: u64) -> Option<&'static str> {
        if self.reverted {
            Some("returned_to_tracking")
        } else if self.terminal_bytes.is_some_and(|n| n != bytes) {
            Some("post_terminal_activity")
        } else {
            None
        }
    }

    fn transitional(&self, sample: &Sample) -> bool {
        // Never promote the previously observed ambiguous 522 plateau, or a
        // plateau still carrying the last incomplete observation's raw word.
        sample.bits == Some(522) || sample.bits == self.in_progress
    }
}

impl State {
    pub(super) fn validate_observation(&mut self, v: &Value, sample: &Sample, image: u64) -> bool {
        let check = &mut self.validation;
        // Zero-length initialization is legitimate before a nonzero image total
        // is established, including positive preliminary transferred counts
        // within the authorized promotion extent. Subsequently all aliases must
        // describe one image, including observations before the final pair.
        let received = sample.counters[1];
        let length = sample.counters[4];
        let preliminary = !check.established
            && length == Some(0)
            && received.is_some_and(|n| n <= self.size.saturating_sub(image))
            && sample.percent == Some(0)
            && number(&v["error"]) == Some(0);
        let transition_to_established = !check.established && length == Some(image);
        let skip_counter_regression = transition_to_established && self.last.counters[4] == Some(0);
        let counters_valid = preliminary || (length == Some(image) && received <= length);
        self.inconsistent |= !sample
            .bits
            .is_some_and(|n| u32::try_from(n).is_ok() && Sample::agrees(v, "bits", n))
            || !counters_valid
            || (!sample.complete_image && !sample.aliases_agree(v));
        if transition_to_established {
            check.established = true;
        }
        if !sample.complete_image {
            self.inconsistent |= !matches!(sample.percent, Some(0..=99)) || received == Some(image);
            check.reverted |= check.terminal_bytes.is_some();
            check.in_progress = sample.bits;
            self.tracking_patch = !self.inconsistent;
            return skip_counter_regression;
        }

        // A repeated GET can leave the unique union unchanged. Freeze gross
        // production at the first complete sample, even if the pair shifts.
        check
            .terminal_bytes
            .get_or_insert_with(|| self.bytes.as_ref().map_or(0, |b| b.load(Ordering::Relaxed)));
        check.complete_polls = check.complete_polls.saturating_add(1);
        if check.transitional(sample) {
            self.timing = true;
            check.reverted |= self.last.complete_image && !check.transitional(&self.last);
        }
        skip_counter_regression
    }

    pub(super) fn confirmed_states(&self, a: &Sample, b: &Sample) -> bool {
        // A changing word can cost one extra independent sample. Do not
        // require a specific bit pattern to persist indefinitely.
        !self.validation.transitional(a)
            && !self.validation.transitional(b)
            && (self.validation.complete_polls >= 3
                // Cumulative whole-file reports have the same meaning
                // over the entire task, regardless of pause count.
                || (self.http.boundary == Some(0) && self.native.base == 0)
                || a.bits == b.bits
                || (a.bits == Some(526) && b.bits == Some(531)))
    }

    pub(super) fn needs_confirmation(&self, a: &Sample, b: &Sample) -> bool {
        let bytes = self.bytes.as_ref().map_or(0, |n| n.load(Ordering::Relaxed));
        self.tracking_patch
            && self.validation.activity_veto(bytes).is_none()
            && !self.confirmed_states(a, b)
    }
}
