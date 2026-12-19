use super::Evidence;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicU64, Ordering},
};

pub(crate) type Span = (u64, u64);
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

// Only count the portion of each authorized body actually produced. A
// disconnected client cannot erase earlier bytes or fill an unseen gap.
#[derive(Default)]
pub(super) struct Coverage {
    produced: Union,
    invalid: bool,
    exhausted: bool,
    active: u64,
    partial: u64,
    interrupted: u64,
    repeated: u64,
    status: [u64; 5],
    head: u64,
    first: Vec<Span>,
    last: Option<Span>,
}

impl Coverage {
    fn observe(&mut self, status: u16, head: bool, span: Option<Span>) {
        if let Some(i) = [200, 206, 404, 405, 416].iter().position(|&v| v == status) {
            self.status[i] = self.status[i].saturating_add(1);
        }
        if head {
            self.head = self.head.saturating_add(1)
        }
        if let Some((a, b)) = span.filter(|_| status == 206) {
            if self.first.len() < 6 {
                self.first.push((a, b))
            }
            self.last = span;
        }
    }

    fn close(&mut self, size: u64, (start, end): Span, bytes: u64, success: bool) {
        let Some(actual) = start
            .checked_add(bytes)
            .filter(|&n| n <= end && end <= size)
        else {
            self.invalid = true;
            return;
        };
        self.partial += u64::from(actual < end);
        self.interrupted += u64::from(!success);
        if self
            .produced
            .0
            .get(self.produced.0.partition_point(|&(_, b)| b <= start))
            .is_some_and(|&(a, b)| bytes > 0 && a <= start && b >= actual)
        {
            self.repeated += 1;
        }
        self.exhausted |= !self.produced.add((start, actual));
    }

    pub(super) fn verify(&self, size: u64) -> Result<(), &'static str> {
        if self.invalid || self.active != 0 {
            return Err("accounting_failure");
        }
        if self.produced.0 != [(0, size)] {
            return Err(if self.exhausted {
                "coverage_unavailable"
            } else {
                "missing_unique_bytes"
            });
        }
        Ok(())
    }

    pub(super) fn summary(&self, size: u64, bytes: u64) -> String {
        let (unique, spans) = self.produced.describe(size);
        let reliable = !self.invalid && !self.exhausted && self.active == 0;
        let overlap = if reliable {
            bytes.saturating_sub(unique).to_string()
        } else {
            "unknown".into()
        };
        format!(
            "http bytes={bytes} reliable={reliable} capacity_exhausted={} pending={} 200/206/404/405/416={:?} HEAD={} partial={} interrupted={}\n  produced {spans} overlap={overlap} fully_repeated={} first={:?} last={:?}",
            self.exhausted,
            self.active,
            self.status,
            self.head,
            self.partial,
            self.interrupted,
            self.repeated,
            self.first,
            self.last
        )
    }
}
// Exactly one request per connection (keep_alive is disabled). Commit only
// once, after Hyper returns or its future is dropped. No body-chunk lock.
pub(crate) struct Connection {
    pub(crate) evidence: Evidence,
    pub(crate) span: Arc<OnceLock<Span>>,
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
                s.http.interrupted = s.http.interrupted.saturating_add(1)
            }
        })
    }
}

impl Evidence {
    pub(crate) fn response(&self, status: u16, head: bool, span: Option<Span>) {
        self.update(|s| s.http.observe(status, head, span))
    }
    pub(crate) fn lost(&self) {
        self.update(|s| s.http.invalid = true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disjoint_gaps_repeats_and_incomplete_responses_above_four_gib() {
        let n = (1u64 << 32) + 100;
        let mut c = Coverage::default();
        c.close(n, (n - 10, n), 10, true);
        c.close(n, (10, 30), 20, true);
        c.close(n, (10, 30), 20, true);
        c.close(n, (20, 40), 10, false);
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
        c.close(n, (0, n), n, false);
        let s = c.summary(n, 60 + n);
        assert!(s.contains("produced unique=4294967396 missing=0"));
        c.close(n, (u64::MAX - 1, u64::MAX), 2, true);
        assert!(c.invalid);
    }

    #[test]
    fn one_missing_byte_matters_even_with_repeated_and_interrupted_reads() {
        let mut c = Coverage::default();
        c.close(1024, (0, 1024), 128, false);
        c.close(1024, (0, 128), 128, true);
        c.close(1024, (129, 1024), 895, true);
        assert_eq!(c.verify(1024), Err("missing_unique_bytes"));
        c.close(1024, (128, 129), 1, true);
        assert_eq!(c.verify(1024), Ok(()));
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
