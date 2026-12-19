use super::Evidence;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU64, Ordering},
};

type Span = (u64, u64);
#[derive(Clone, Copy)]
pub(crate) struct Dispatch {
    pub span: Span,
    setup: bool,
    segment: usize,
}

// A dispatch belongs to the same segment until resume_task is sent.
// Its close may arrive later, even after the retry that supersedes it.
const MAX_PAUSES: usize = 64;

#[derive(Default)]
struct Segment {
    frozen: Option<u64>,
    candidate: Option<u64>,
    clean: Union,
    interrupted: Union,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disjoint_gaps_repeats_and_incomplete_responses_above_four_gib() {
        let n = (1u64 << 32) + 100;
        let mut c = Coverage::default();
        c.finish(n, (n - 10, n), 10, true);
        c.finish(n, (10, 30), 20, true);
        c.finish(n, (10, 30), 20, true);
        c.finish(n, (20, 40), 10, false);
        let s = c.summary(n, 60);
        for value in [
            "unique=30",
            "overlap=30",
            "fully_repeated=2",
            "first_gaps=[(0, 10), (30, 4294967386)]",
            "partial=1",
            "interrupted=1",
        ] {
            assert!(s.contains(value), "{s}");
        }
        c.finish(n, (0, n), n, false);
        let s = c.summary(n, 60 + n);
        assert!(
            s.contains("produced unique=4294967396 missing=0") && s.contains("clean unique=30")
        );
        c.finish(n, (u64::MAX - 1, u64::MAX), 2, true);
        assert!(c.invalid);
    }

    #[test]
    fn repeated_probes_cannot_supply_missing_bulk_and_history_is_bounded() {
        let mut c = Coverage {
            boundary: Some(0),
            ..Coverage::default()
        };
        let probe = Dispatch {
            span: (0, 1024),
            setup: true,
            segment: 0,
        };
        c.close(1024, probe, 64, false);
        c.close(1024, probe, 256, false);
        c.finish(1024, (64, 128), 64, true);
        c.finish(1024, (129, 1024), 895, true);
        assert_eq!(c.produced.0, [(0, 1024)]);
        assert!(c.verify(1024, c.closed_bytes).is_err());
        c.finish(1024, (128, 129), 1, true);
        assert_eq!(c.verify(1024, c.closed_bytes), Ok(()));
        for _ in 0..=MAX_PAUSES {
            c.begin_pause();
            c.begin_resume(128);
        }
        assert_eq!(c.history.len(), MAX_PAUSES);
        assert_eq!(c.verify(1024, c.closed_bytes), Err("accounting_failure"));
    }

    #[test]
    fn randomized_merge_matches_byte_oracle() {
        let mut oracle = [false; 257];
        let mut u = Union::default();
        let mut seed = 73u64;
        for _ in 0..2000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let start = (seed % 257) as usize;
            let end = (start + 1 + ((seed >> 32) % 13) as usize).min(257);
            oracle[start..end].fill(true);
            assert!(u.add((start as u64, end as u64)));
            assert!(u.0.windows(2).all(|w| w[0].1 < w[1].0));
            for (i, b) in oracle.iter().enumerate() {
                assert_eq!(*b, u.0.iter().any(|&(a, z)| (a..z).contains(&(i as u64))));
            }
        }
    }
}
const LIMIT: usize = 1024;

#[derive(Default)]
struct Union(Vec<Span>);

impl Union {
    fn add(&mut self, (mut start, mut end): Span) -> bool {
        if start >= end {
            return true;
        }
        let i = self.0.partition_point(|&(_, b)| b < start);
        let mut j = i;
        while let Some(&(a, b)) = self.0.get(j) {
            if a > end {
                break;
            }
            start = start.min(a);
            end = end.max(b);
            j += 1;
        }
        if i == j {
            if self.0.len() == LIMIT || self.0.try_reserve(1).is_err() {
                return false;
            }
            self.0.insert(i, (start, end));
        } else {
            self.0[i] = (start, end);
            self.0.drain(i + 1..j);
        }
        true
    }

    fn through(&self, from: u64) -> u64 {
        let i = self.0.partition_point(|&(_, end)| end <= from);
        self.0
            .get(i)
            .filter(|&&(start, _)| start <= from)
            .map_or(from, |&(_, end)| end)
    }

    fn describe(&self, size: u64) -> (u64, String) {
        let mut unique = 0u64;
        let mut cursor = 0;
        let mut gaps = 0;
        let mut examples = Vec::new();
        let mut largest = (0, 0);
        for &(a, b) in self.0.iter().chain(std::iter::once(&(size, size))) {
            if cursor < a {
                gaps += 1;
                if examples.len() < 3 {
                    examples.push((cursor, a));
                }
            }
            // Disjoint, sorted and already checked against size.
            unique += b - a;
            if b - a > largest.1 - largest.0 {
                largest = (a, b)
            }
            cursor = b;
        }
        (
            unique,
            format!(
                "unique={unique} missing={} gaps={gaps} first_gaps={examples:?} regions={} largest={largest:?}",
                size - unique,
                self.0.len()
            ),
        )
    }
}

#[derive(Default)]
pub(super) struct Coverage {
    history: Vec<Segment>,
    current: Segment,
    pausing: bool,
    segment_spans: usize,
    probe_end: u64,
    pub(super) boundary: Option<u64>,
    setup_prefix: u64,
    promotion: bool,
    bulk_started: bool,
    interrupted_bulk: bool,
    crossed_boundary: bool,
    produced: Union,
    clean: Union,
    status: [u64; 5],
    head: u64,
    partial: u64,
    interrupted: u64,
    active: u64,
    exhausted: bool,
    invalid: bool,
    closed_bytes: u64,
    first: Vec<Span>,
    last: Option<Span>,
    repeated: u64,
    // Adjacent 206 runs in dispatch order are observations, not phase labels.
    run: Option<Span>,
    longest: Option<Span>,
}

impl Coverage {
    pub(super) fn begin_pause(&mut self) {
        self.pausing = self.boundary.is_some();
    }

    pub(super) fn abort_pause(&mut self) {
        self.interrupted_bulk |= !self.current.interrupted.0.is_empty();
        self.pausing = false;
    }

    pub(super) fn begin_resume(&mut self, at: u64) {
        if !std::mem::take(&mut self.pausing) {
            return;
        }
        if self.history.len() == MAX_PAUSES || self.history.try_reserve(1).is_err() {
            self.exhausted = true;
            return;
        }
        self.history.push(std::mem::take(&mut self.current));
        self.current.frozen = self.boundary.and_then(|p| p.checked_add(at));
    }

    pub(super) fn rebased(&mut self, at: u64) {
        self.current.candidate = self.boundary.and_then(|p| p.checked_add(at));
    }

    // Fold file coordinates in control order, independent of response close order.
    // Clean replay replaces exactly the bytes it covers. Only the unreplayed
    // prefix of a controlled interruption needs a retained checkpoint.
    fn verified_end(&self) -> Result<u64, &'static str> {
        let offset = self.boundary.unwrap_or(0);
        let mut cursor = if offset == 0 {
            self.setup_prefix
        } else {
            offset
        };
        let first = self.history.first().unwrap_or(&self.current);
        if self.probe_end > first.clean.through(cursor) {
            return Err("interrupted_bulk_response");
        }
        for (previous, next) in self
            .history
            .iter()
            .zip(self.history.iter().skip(1).chain([&self.current]))
        {
            cursor = previous.clean.through(cursor);
            if previous.interrupted.0.is_empty() && next.candidate.is_none() {
                continue;
            }
            let floor = next.frozen.ok_or("unacknowledged_pause")?;
            let &(cut, _) = next.clean.0.first().ok_or("missing_resume_range")?;
            if next.candidate.is_some_and(|n| n != cut) {
                return Err("restart_total_conflict");
            }
            if cut > cursor && (cut < floor || previous.interrupted.through(cursor) < cut) {
                return Err("unsupported_pause_span");
            }
            // A disconnected range behind the restart that doesn't reach
            // it is neither a replay nor evidence for this checkpoint.
            if previous.interrupted.0.iter().any(|&(_, end)| end < cut) {
                return Err("interrupted_bulk_response");
            }
            // A retry can start before the clean prefix ends.
            cursor = cursor.max(cut);
        }
        if self.pausing || (self.current.candidate.is_some() && self.history.is_empty()) {
            return Err("unacknowledged_pause");
        }
        Ok(self.current.clean.through(cursor))
    }

    fn restart_summary(&self) -> String {
        let end = self.verified_end();
        let count = self
            .history
            .iter()
            .filter(|p| !p.interrupted.0.is_empty())
            .count();
        format!(
            "reconciled_pauses={} frozen_file={:?} candidate_file={:?} resumed_range={:?} verified_end={end:?}",
            if end == Ok(self.produced.through(0)) && !self.interrupted_bulk {
                count
            } else {
                0
            },
            self.current.frozen,
            self.current.candidate,
            self.current.clean.0.first()
        )
    }

    fn observe(&mut self, status: u16, head: bool, span: Option<Span>) {
        if let Some(i) = [200, 206, 404, 405, 416].iter().position(|&v| v == status) {
            self.status[i] = self.status[i].saturating_add(1);
        } else {
            self.invalid = true
        }
        if head {
            self.head = self.head.saturating_add(1)
        }
        if let Some((a, b)) = span.filter(|_| status == 206) {
            if self.first.len() < 6 {
                self.first.push((a, b))
            }
            self.last = span;
            let start = self.run.filter(|&(_, end)| end == a).map_or(a, |(s, _)| s);
            self.run = Some((start, b));
            if self.longest.is_none_or(|(s, e)| b - start > e - s) {
                self.longest = self.run
            }
        }
    }

    #[cfg(test)]
    fn finish(&mut self, size: u64, span: Span, bytes: u64, success: bool) {
        self.close(
            size,
            Dispatch {
                span,
                setup: false,
                segment: 0,
            },
            bytes,
            success,
        )
    }

    fn close(&mut self, size: u64, request: Dispatch, bytes: u64, success: bool) {
        let (start, end) = request.span;
        let Some(actual) = start
            .checked_add(bytes)
            .filter(|&n| n <= end && end <= size)
        else {
            self.invalid = true;
            return;
        };
        let Some(sum) = self.closed_bytes.checked_add(bytes) else {
            self.invalid = true;
            return;
        };
        self.closed_bytes = sum;
        if let Some(offset) = self.boundary
            && !self.exhausted
        {
            let controlled = self.pausing || request.segment < self.history.len();
            let segment = self
                .history
                .get_mut(request.segment)
                .unwrap_or(&mut self.current);
            let old_count = segment.clean.0.len() + segment.interrupted.0.len();
            if success && actual == end {
                self.crossed_boundary |= start < offset && end > offset;
                self.promotion |= start < offset && end == offset;
                if start >= offset && (!request.setup || start == 0) {
                    self.exhausted |= !segment.clean.add((start, end));
                }
            } else if request.setup {
                // A probe may establish the initial header once. Repeats
                // cannot extend it, bridge image gaps or substantiate a cut.
                if start == 0
                    && request.segment == 0
                    && !controlled
                    && actual > 0
                    && actual < size
                    && (offset == 0 || actual <= offset)
                {
                    self.setup_prefix = if self.setup_prefix == 0 {
                        actual
                    } else {
                        self.setup_prefix.min(actual)
                    };
                }
                if offset == 0 && request.segment == 0 {
                    self.probe_end = self.probe_end.max(actual);
                } else if actual > offset
                    && !segment.frozen.is_some_and(|n| offset == 0 && actual <= n)
                {
                    self.interrupted_bulk = true;
                }
            } else if controlled && start >= offset && bytes > 0 {
                self.exhausted |= !segment.interrupted.add((start, actual));
            } else {
                self.interrupted_bulk = true;
            }
            self.segment_spans = self.segment_spans - old_count
                + segment.clean.0.len()
                + segment.interrupted.0.len();
            self.exhausted |= self.segment_spans > LIMIT;
        }
        if actual < end {
            self.partial = self.partial.saturating_add(1)
        }
        if !success {
            self.interrupted = self.interrupted.saturating_add(1)
        }
        if self.exhausted {
            return;
        }
        if bytes > 0
            && self
                .produced
                .0
                .get(self.produced.0.partition_point(|&(_, b)| b <= start))
                .is_some_and(|&(a, b)| a <= start && b >= actual)
        {
            self.repeated = self.repeated.saturating_add(1);
        }
        if !self.produced.add((start, actual))
            || (success && actual == end && !self.clean.add((start, end)))
        {
            self.exhausted = true;
        }
    }

    fn reliable(&self, bytes: u64) -> bool {
        !self.invalid && !self.exhausted && self.active == 0 && self.closed_bytes == bytes
    }

    pub(super) fn verify(&self, size: u64, bytes: u64) -> Result<(), &'static str> {
        if self.active != 0 {
            return Err("pending_http_clients");
        }
        if !self.reliable(bytes) {
            return Err("accounting_failure");
        }
        if self.status[2..] != [0, 0, 0] {
            return Err("callback_error");
        }
        if self.crossed_boundary {
            return Err("unauthorized_boundary_crossing");
        }
        if self.interrupted_bulk {
            return Err("interrupted_bulk_response");
        }
        if self.produced.0 != [(0, size)] {
            return Err("missing_unique_bytes");
        }
        let offset = self.boundary.unwrap_or(0);
        if offset > 0 && (!self.promotion || self.clean.through(self.setup_prefix) < offset) {
            return Err("missing_promotion_coverage");
        }
        if self.verified_end()? != size {
            return Err("missing_image_coverage");
        }
        Ok(())
    }

    pub(super) fn summary(&self, size: u64, bytes: u64) -> String {
        let (unique, p) = self.produced.describe(size);
        let (_, c) = self.clean.describe(size);
        let reliable = self.reliable(bytes);
        let overlap = if reliable {
            bytes.checked_sub(unique).map(|n| n.to_string())
        } else {
            None
        };
        format!(
            "http bytes={bytes} reliable={reliable} capacity_exhausted={} pending={} 200/206/404/405/416={:?} HEAD={} partial={} interrupted={}\n  produced {p} overlap={} fully_repeated={}\n  clean {c} {}\n  ranges first={:?} last={:?} longest_adjacent_run={:?}",
            self.exhausted,
            self.active,
            self.status,
            self.head,
            self.partial,
            self.interrupted,
            overlap.as_deref().unwrap_or("unknown"),
            self.repeated,
            self.restart_summary(),
            self.first,
            self.last,
            self.longest
        )
    }
}

// Exactly one request per connection (keep_alive is disabled). Commit only
// once, after Hyper returns or its future is dropped. No body-chunk lock.
pub(crate) struct Connection {
    pub(crate) evidence: Evidence,
    pub(crate) span: Arc<OnceLock<Dispatch>>,
    bytes: Arc<AtomicU64>,
    pub(crate) success: bool,
}

impl Connection {
    pub(crate) fn new(evidence: Evidence, bytes: Arc<AtomicU64>) -> Self {
        let span = Arc::default();
        evidence.update(|s| {
            s.http.active = s.http.active.saturating_add(1);
        });
        Self {
            evidence,
            span,
            bytes,
            success: false,
        }
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.evidence.update(|s| {
            s.http.active = s.http.active.saturating_sub(1);
            if let Some(&span) = self.span.get() {
                s.http.close(
                    s.size,
                    span,
                    self.bytes.load(Ordering::Relaxed),
                    self.success,
                );
            } else if !self.success {
                s.http.interrupted_bulk = true;
                s.http.interrupted = s.http.interrupted.saturating_add(1)
            }
        })
    }
}

impl Evidence {
    // Capture admission order under the same lock that marks the first bulk request.
    pub(crate) fn dispatch(&self, span: Span) -> Dispatch {
        let mut setup = false;
        let mut segment = 0;
        self.update(|s| {
            let h = &mut s.http;
            if let Some(offset) = h.boundary {
                segment = h.history.len();
                let (start, end) = span;
                setup = end == s.size
                    && if offset == 0 {
                        (segment == 0 && !h.bulk_started)
                            || (h.current.frozen.is_some_and(|n| start < n)
                                && h.current.clean.0.is_empty())
                    } else {
                        start < offset && (!h.bulk_started || h.current.frozen.is_some())
                    };
                if offset > 0 {
                    h.bulk_started |= start >= offset || end == offset
                } else if !setup && start <= h.setup_prefix && end > h.setup_prefix {
                    h.bulk_started = true
                }
                if s.native.frozen.is_some() && h.pausing && !setup && start >= offset {
                    h.interrupted_bulk = true;
                }
            }
        });
        Dispatch {
            span,
            setup,
            segment,
        }
    }
    pub(crate) fn response(&self, status: u16, head: bool, span: Option<Span>) {
        self.update(|s| s.http.observe(status, head, span))
    }
    pub(crate) fn lost(&self) {
        self.update(|s| s.http.invalid = true)
    }
}
