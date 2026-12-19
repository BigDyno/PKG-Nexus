//! Session-only queue checks. Keep receiver replies out of logs and preferences.
use super::*;
use nexus_engine::Lookup;
use std::{
    collections::{BTreeMap, HashSet},
    time::Duration,
};

#[derive(Default, Clone, Copy, Serialize, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Idle,
    Checking,
    Completed,
    Cancelled,
    Stale,
    Unavailable,
}

#[derive(Clone, Serialize, Debug, PartialEq, Eq)]
pub(super) enum Presence {
    // Decimal text avoids rounding u64 values at the JavaScript boundary.
    Present { bytes: Option<String> },
    Absent,
    Unknown,
}
impl From<Lookup> for Presence {
    fn from(result: Lookup) -> Self {
        match result {
            Lookup::Present { bytes } => Self::Present {
                bytes: bytes.map(|n| n.to_string()),
            },
            Lookup::NotPresent => Self::Absent,
            Lookup::Unknown(_) => Self::Unknown,
        }
    }
}
type Results = BTreeMap<String, Presence>;

#[derive(Default)]
pub(super) struct Inventory {
    revision: u64,
    phase: Phase,
    checked: Option<u64>,
    results: Results,
    progress: (usize, usize),
    pending: Option<std::time::Instant>,
    auto_done: Option<oneshot::Receiver<()>>,
    cancelled: HashSet<String>,
    cancel: Option<oneshot::Sender<()>>,
}
#[derive(Serialize)]
pub(super) struct Snapshot {
    automatic: bool,
    revision: u64,
    phase: Phase,
    checked: Option<u64>,
    progress: (usize, usize),
    results: Option<Results>,
}

impl Inventory {
    pub(super) fn snapshot(&self, seen: Option<u64>) -> Snapshot {
        Snapshot {
            automatic: self.auto_done.is_some(),
            revision: self.revision,
            phase: self.phase,
            checked: self.checked,
            progress: self.progress,
            results: (seen != Some(self.revision)).then(|| self.results.clone()),
        }
    }
    pub(super) fn generation(&self) -> u64 {
        self.revision
    }
    fn reset(&mut self, phase: Phase) {
        self.pending = None;
        self.cancelled.clear();
        if let Some(tx) = self.cancel.take() {
            let _ = tx.send(());
        }
        self.revision += 1;
        self.results.clear();
        self.phase = phase;
        self.progress = (0, 0);
        self.checked = None;
    }
    pub(super) fn invalidate(&mut self) {
        self.reset(if self.phase == Phase::Idle {
            Phase::Idle
        } else {
            Phase::Stale
        });
    }
    fn begin(&mut self, count: usize) -> (u64, oneshot::Receiver<()>) {
        self.reset(Phase::Checking);
        let (tx, rx) = oneshot::channel();
        self.cancel = Some(tx);
        self.progress = (0, count);
        (self.revision, rx)
    }
    fn finish(&mut self, generation: u64, results: Results) {
        if self.revision != generation || self.phase != Phase::Checking {
            return;
        }
        self.cancel = None;
        self.revision += 1;
        self.results.extend(results);
        self.checked = Some(timestamp());
        self.phase = Phase::Completed;
    }
}

impl Settings {
    pub(super) fn same_receiver(&self, other: &Self) -> bool {
        self.local == other.local
            && self.ip == other.ip
            && self.port == other.port
            && self.profile == other.profile
    }
}

// Match the complete content-ID grammar used by the existing queue display.
// Never accept an IPC-supplied title or derive it from a filename.
fn title(content: &str) -> Option<&str> {
    let b = content.as_bytes();
    (b.len() == 36
        && b[..2].iter().all(u8::is_ascii_uppercase)
        && b[2..6].iter().all(u8::is_ascii_digit)
        && b[6] == b'-'
        && b[7..11].iter().all(u8::is_ascii_uppercase)
        && b[11..16].iter().all(u8::is_ascii_digit)
        && b[16] == b'_'
        && b[17..19].iter().all(u8::is_ascii_digit)
        && b[19] == b'-'
        && b[20..]
            .iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()))
    .then(|| &content[7..16])
}
fn titles(rows: Vec<Row>) -> Vec<String> {
    let mut seen = HashSet::new();
    rows.iter()
        .filter_map(|r| title(&r.meta.content_id))
        .filter(|id| seen.insert(*id))
        .map(str::to_owned)
        .collect()
}

impl Model {
    pub(super) fn receiver_changed(&mut self, next: &Settings) {
        if !self.prefs.settings.same_receiver(next) {
            self.verified = None;
            self.detection = None;
            self.inventory.invalidate();
        } else if !next.auto_check {
            self.inventory.pending = None;
            if self.inventory.auto_done.is_some() {
                self.cancel_check();
            }
        }
    }

    pub(super) fn request_check(&mut self) {
        let prefs = &self.prefs.settings;
        if prefs.auto_check
            && !self.queue.is_empty()
            && self
                .verified
                .as_ref()
                .is_some_and(|(v, _)| v.same_receiver(prefs))
        {
            self.inventory.pending = Some(std::time::Instant::now() + Duration::from_millis(450));
        }
    }

    fn cancel_check(&mut self) {
        if self.inventory.phase == Phase::Checking {
            self.inventory.reset(Phase::Cancelled);
            // New additions can still be checked. Don't requeue cancelled titles.
            self.inventory.cancelled = titles(self.queue.rows()).into_iter().collect();
        }
    }

    pub(super) fn defer_auto(&mut self) {
        if self.inventory.auto_done.is_some()
            && let Some(tx) = self.inventory.cancel.take()
        {
            let _ = tx.send(());
            self.inventory.revision += 1;
            self.inventory.phase = if self.inventory.checked.is_some() {
                Phase::Completed
            } else {
                Phase::Idle
            };
            self.request_check();
        }
    }

    pub(super) fn take_auto(&mut self, now: std::time::Instant) -> Option<Job> {
        if self.inventory.pending? > now
            || self.testing
            || self.queue.paused
            || self.queue.active.is_some()
            || self.confirming
            || self.scan.is_some()
            || !self.results.is_empty()
        {
            return None;
        }
        self.inventory.pending = None;
        let settings = self.prefs.settings.clone();
        if !settings.auto_check || !self.verified.as_ref()?.0.same_receiver(&settings) {
            return None;
        }
        let all = titles(self.queue.rows());
        let current: HashSet<_> = all.iter().collect();
        self.inventory.cancelled.retain(|id| current.contains(id));
        let ids: Vec<_> = all
            .into_iter()
            .filter(|id| {
                !self.inventory.results.contains_key(id) && !self.inventory.cancelled.contains(id)
            })
            .collect();
        if ids.is_empty() {
            return None;
        }
        self.begin_receiver_check().ok()?;
        let (done, rx) = oneshot::channel();
        self.inventory.auto_done = Some(rx);
        let (tx, cancel) = oneshot::channel();
        self.inventory.cancel = Some(tx);
        self.inventory.revision += 1;
        self.inventory.phase = Phase::Checking;
        self.inventory.progress = (0, ids.len());
        Some(Job {
            settings,
            ids,
            revision: self.queue.revision,
            generation: self.inventory.revision,
            cancel,
            done: Some(done),
        })
    }
    fn reserve_check(&mut self, settings: &Settings, revision: u64) -> Result<Vec<String>> {
        if self.queue.revision != revision {
            return Err(Fault::NoPackage);
        }
        if !self
            .verified
            .as_ref()
            .is_some_and(|(v, _)| v.same_receiver(settings))
        {
            return Err(Fault::Unverified);
        }
        let ids = titles(self.queue.rows());
        if ids.is_empty() {
            return Err(Fault::NoTitles);
        }
        self.begin_receiver_check()?;
        Ok(ids)
    }
}

#[tauri::command]
pub(super) fn cancel_console_check(state: State<Shared>) {
    state.lock().unwrap().cancel_check();
}

// Wait only for the cancelled future to drop, never for a receiver timeout.
pub(super) async fn yield_to_user(state: &Shared) {
    let done = {
        let mut s = state.lock().unwrap();
        s.defer_auto();
        s.inventory.auto_done.take()
    };
    if let Some(done) = done {
        let _ = done.await;
    }
}

pub(super) struct Job {
    settings: Settings,
    ids: Vec<String>,
    revision: u64,
    generation: u64,
    cancel: oneshot::Receiver<()>,
    done: Option<oneshot::Sender<()>>,
}

#[tauri::command]
pub(super) async fn check_console(
    state: State<'_, Shared>,
    settings: Settings,
    revision: u64,
) -> Result<()> {
    yield_to_user(&state).await;
    let job = {
        let mut s = state.lock().unwrap();
        let ids = s.reserve_check(&settings, revision)?;
        let (generation, cancel) = s.inventory.begin(ids.len());
        Job {
            settings,
            ids,
            revision,
            generation,
            cancel,
            done: None,
        }
    };
    job.run(&state).await
}

impl Job {
    pub(super) async fn run(mut self, state: &Shared) -> Result<()> {
        let automatic = self.done.is_some();
        let result = tokio::select! {
            biased;
            _ = &mut self.cancel => Err(Fault::Cancelled),
            result = async {
                let receiver=self.settings.receiver(None)?;
                collect(state,&self.ids,self.revision,self.generation,automatic,|id|receiver.lookup(id)).await
            } => result
        };
        self.complete(state, result)
    }
    fn complete(self, state: &Shared, result: Result<Results>) -> Result<()> {
        let mut s = state.lock().unwrap();
        s.testing = false;
        s.inventory.auto_done = None;
        if s.inventory.revision != self.generation {
            return Ok(());
        }
        match result {
            Ok(values) => {
                s.inventory.progress.0 = s.inventory.progress.1;
                s.inventory.finish(self.generation, values);
                let current: HashSet<_> = titles(s.queue.rows()).into_iter().collect();
                s.inventory.results.retain(|id, _| current.contains(id));
                Ok(())
            }
            Err(e) => {
                if matches!(
                    e,
                    Fault::Network | Fault::Timeout | Fault::Address | Fault::Interface
                ) {
                    s.verified = None;
                    s.detection = None;
                    s.inventory.reset(Phase::Unavailable);
                } else {
                    s.inventory.invalidate();
                }
                Err(e)
            }
        }
    }
}

async fn collect<'a, F: Future<Output = Lookup>>(
    state: &Shared,
    ids: &'a [String],
    revision: u64,
    generation: u64,
    automatic: bool,
    lookup: impl Fn(&'a str) -> F,
) -> Result<Results> {
    let mut results = Results::new();
    let mut current_revision = revision;
    let mut retained = None;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(120);
    for (i, id) in ids.iter().enumerate() {
        {
            let mut s = state.lock().unwrap();
            if s.inventory.revision != generation {
                return Err(Fault::Cancelled);
            }
            s.inventory.progress.0 = i;
            if s.queue.revision != current_revision {
                current_revision = s.queue.revision;
                retained = Some(titles(s.queue.rows()).into_iter().collect::<HashSet<_>>());
            }
        }
        if retained.as_ref().is_some_and(|ids| !ids.contains(id)) {
            continue;
        }
        let value = if tokio::time::Instant::now() >= deadline {
            Presence::Unknown
        } else {
            let reply = tokio::time::timeout_at(deadline, lookup(id))
                .await
                .unwrap_or(Lookup::Unknown(Fault::Timeout));
            if automatic
                && let Lookup::Unknown(
                    e @ (Fault::Network | Fault::Timeout | Fault::Interface | Fault::Address),
                ) = reply
            {
                return Err(e);
            }
            Presence::from(reply)
        };
        results.insert(id.clone(), value);
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn queue() -> Model {
        let dir = tempfile::tempdir().unwrap();
        let mut model = Model::default();
        for (i, title) in [
            "TEST00001",
            "TEST00001",
            "TEST00002",
            "TEST00003",
            "TEST00004",
        ]
        .iter()
        .enumerate()
        {
            let path = dir.path().join(format!("{i}.pkg"));
            let mut p = vec![0; 2048];
            p[..4].copy_from_slice(b"\x7fCNT");
            p[19] = 1;
            p[26] = 5;
            p[64..100].copy_from_slice(format!("IV0000-{title}_00-0123456789ABCDEF").as_bytes());
            p[0x430..0x438].copy_from_slice(&2048u64.to_be_bytes());
            fs::write(&path, p).unwrap();
            model
                .queue
                .append(vec![nexus_engine::PackageRef::inspect(&path).unwrap()])
                .unwrap();
        }
        model.prefs.settings.local = "192.168.1.10".into();
        model.prefs.settings.ip = "192.168.1.20".into();
        model.verified = Some((model.prefs.settings.clone(), 1));
        model
    }

    fn due() -> std::time::Instant {
        std::time::Instant::now() + Duration::from_secs(1)
    }

    #[test]
    fn verification_coalesces_one_worker_for_both_profiles_and_checks_only_missing_titles() {
        for profile in [Profile::Rawblue, Profile::Classic] {
            let mut s = queue();
            s.verified = None;
            s.request_check();
            assert!(s.inventory.pending.is_none());
            s.prefs.settings.profile = profile;
            s.mark_verified(s.prefs.settings.clone());
            let first = s.inventory.pending.unwrap();
            s.request_check();
            assert!(s.take_auto(first - Duration::from_millis(1)).is_none());
            let job = s.take_auto(due()).unwrap();
            assert_eq!(job.ids.len(), 4);
            assert!(s.take_auto(due()).is_none());
            let values = job
                .ids
                .iter()
                .take(3)
                .map(|id| (id.clone(), Presence::Absent))
                .collect();
            let state = Arc::new(Mutex::new(s));
            job.complete(&state, Ok(values)).unwrap();
            let mut s = state.lock().unwrap();
            s.request_check();
            let job = s.take_auto(due()).unwrap();
            assert_eq!(job.ids, ["TEST00004"]);
            drop(s);
            job.complete(
                &state,
                Ok(Results::from([("TEST00004".into(), Presence::Unknown)])),
            )
            .unwrap();
            let mut s = state.lock().unwrap();
            assert_eq!(s.inventory.results.len(), 4);
            s.request_check();
            assert!(s.take_auto(due()).is_none());
        }
    }

    #[tokio::test]
    async fn additions_and_confirmed_scans_coalesce_and_defer_until_idle() {
        let dir = tempfile::tempdir().unwrap();
        let storage = tempfile::tempdir().unwrap();
        let mut s = queue();
        s.persistence =
            crate::persistence::Persistence::start(&storage.path().join("local.pkgnexus.desktop"))
                .0;
        for i in 5..=7 {
            let path = dir.path().join(format!("{i}.pkg"));
            let mut p = vec![0; 2048];
            p[..4].copy_from_slice(b"\x7fCNT");
            p[19] = 1;
            p[26] = 5;
            p[64..100]
                .copy_from_slice(format!("IV0000-TEST0000{i}_00-0123456789ABCDEF").as_bytes());
            p[0x430..0x438].copy_from_slice(&2048u64.to_be_bytes());
            fs::write(&path, p).unwrap();
            if i < 7 {
                s.insert(vec![nexus_engine::PackageRef::inspect(&path).unwrap()])
                    .unwrap();
                assert!(s.inventory.pending.is_some());
                assert!(
                    s.persistence
                        .barrier(&s.queue)
                        .unwrap()
                        .acknowledged()
                        .await
                );
            }
        }
        s.scan = Some(Arc::new(AtomicBool::new(false)));
        assert!(s.take_auto(due()).is_none());
        s.results = scan::discover(vec![dir.path().to_owned()], false, |_| false).results;
        s.scan = None;
        assert!(s.take_auto(due()).is_none());
        let files = s.results.drain(..).filter_map(|c| c.file).collect();
        s.insert(files).unwrap();
        s.begin_receiver_check().unwrap(); // discovery owns the receiver
        assert!(s.take_auto(due()).is_none());
        s.testing = false;
        s.queue.active = Some(1);
        assert!(s.take_auto(due()).is_none());
        s.queue.active = None;
        s.queue.paused = true;
        assert!(s.take_auto(due()).is_none());
        s.queue.paused = false;
        let before = s.queue.revision;
        let job = s.take_auto(due()).unwrap();
        assert_eq!(job.ids.len(), 7);
        assert!(s.persistence.shutdown());
        assert_eq!(s.queue.revision, before);
        assert!(!s.queue.paused && s.queue.active.is_none());
        assert!(s.inventory.pending.is_none());
    }

    #[test]
    fn disabled_cancelled_or_changed_receivers_cannot_restart_or_accept_old_results() {
        let mut s = queue();
        s.request_check();
        let mut next = s.prefs.settings.clone();
        next.auto_check = false;
        s.receiver_changed(&next);
        s.prefs.update(next.clone());
        s.request_check();
        assert!(s.take_auto(due()).is_none());
        s.prefs.settings.auto_check = true;
        s.request_check();
        let mut job = s.take_auto(due()).unwrap();
        s.cancel_check();
        assert_eq!(job.cancel.try_recv(), Ok(()));
        let state = Arc::new(Mutex::new(s));
        job.complete(
            &state,
            Ok(Results::from([("TEST00001".into(), Presence::Absent)])),
        )
        .unwrap();
        let mut s = state.lock().unwrap();
        s.request_check();
        assert!(s.take_auto(due()).is_none());
        assert_eq!(s.inventory.phase, Phase::Cancelled);
        assert!(s.inventory.results.is_empty());
        s.request_check();
        next.auto_check = true;
        next.ip = "192.168.1.42".into();
        s.receiver_changed(&next);
        assert!(s.inventory.pending.is_none());
        s.prefs.update(next.clone());
        s.mark_verified(next.clone());
        let mut job = s.take_auto(due()).unwrap();
        next.auto_check = false;
        s.receiver_changed(&next);
        assert_eq!(job.cancel.try_recv(), Ok(()));
    }

    #[tokio::test]
    async fn unreachable_receiver_cuts_off_batch_until_reverified() {
        let mut s = queue();
        s.request_check();
        let job = s.take_auto(due()).unwrap();
        let state = Arc::new(Mutex::new(s));
        let calls = AtomicU64::new(0);
        let out = collect(&state, &job.ids, job.revision, job.generation, true, |_| {
            calls.fetch_add(1, Ordering::Relaxed);
            std::future::ready(Lookup::Unknown(Fault::Network))
        })
        .await;
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert_eq!(job.complete(&state, out), Err(Fault::Network));
        let mut s = state.lock().unwrap();
        assert_eq!(s.inventory.phase, Phase::Unavailable);
        assert!(s.verified.is_none());
        s.request_check();
        assert!(s.take_auto(due()).is_none());
    }

    #[tokio::test]
    async fn foreground_operation_cancels_inflight_check_before_reserving_receiver() {
        let mut s = queue();
        s.request_check();
        let mut job = s.take_auto(due()).unwrap();
        let state = Arc::new(Mutex::new(s));
        let worker = async {
            (&mut job.cancel).await.unwrap();
            job.complete(&state, Err(Fault::Cancelled)).unwrap();
        };
        tokio::join!(yield_to_user(&state), worker);
        let mut s = state.lock().unwrap();
        assert!(s.inventory.pending.is_some());
        assert!(s.begin_receiver_check().is_ok());
        assert!(s.take_auto(due()).is_none());
    }

    #[test]
    fn running_auto_discarded_after_endpoint_edit_and_reverification() {
        let mut s = queue();
        s.request_check();
        let mut job = s.take_auto(due()).unwrap();
        let mut next = s.prefs.settings.clone();
        next.port = 12800;
        next.profile = Profile::Classic;
        s.receiver_changed(&next);
        s.prefs.update(next.clone());
        assert_eq!(job.cancel.try_recv(), Ok(()));
        let state = Arc::new(Mutex::new(s));
        job.complete(
            &state,
            Ok(Results::from([("TEST00001".into(), Presence::Absent)])),
        )
        .unwrap();
        let mut s = state.lock().unwrap();
        assert!(s.inventory.results.is_empty() && s.take_auto(due()).is_none());
        s.mark_verified(next);
        assert_eq!(
            s.take_auto(due()).unwrap().settings.profile,
            Profile::Classic
        );
    }

    #[test]
    fn submission_refresh_waits_for_transfer_and_confirmation() {
        let mut s = queue();
        s.config = Some(s.prefs.settings.clone());
        let revision = s.queue.revision;
        s.queue.begin(revision, false).unwrap();
        s.publish(Report {
            stage: Stage::Submitting,
            ..Default::default()
        });
        assert!(s.inventory.pending.is_some());
        assert!(s.take_auto(due()).is_none());
        s.publish(Report {
            stage: Stage::ReportedComplete,
            ..Default::default()
        });
        assert!(s.queue.paused && s.take_auto(due()).is_none());
        s.queue.paused = false;
        assert!(s.take_auto(due()).is_some());
    }

    #[test]
    fn requires_matching_validation_revision_and_idle_receiver() {
        let mut s = queue();
        let mut target = s.prefs.settings.clone();
        let rev = s.queue.revision;
        target.port += 1;
        assert_eq!(s.reserve_check(&target, rev), Err(Fault::Unverified));
        target.port -= 1;
        assert_eq!(s.reserve_check(&target, rev - 1), Err(Fault::NoPackage));
        s.queue.paused = true;
        assert_eq!(s.reserve_check(&target, rev), Err(Fault::Busy));
        s.queue.paused = false;
        s.queue.active = Some(1);
        assert_eq!(s.reserve_check(&target, rev), Err(Fault::Busy));
        s.queue.active = None;
        let ids = s.reserve_check(&target, rev).unwrap();
        assert_eq!(ids, ["TEST00001", "TEST00002", "TEST00003", "TEST00004"]);
        assert!(s.testing);
        assert_eq!(s.begin_receiver_check(), Err(Fault::Busy));
        assert_eq!(s.reserve_check(&target, rev), Err(Fault::Busy));
        assert_eq!(title("IV0000-TEST00001_00-not-a-content-id"), None);
        assert_eq!(title("IV0000-test00001_00-0123456789ABCDEF"), None);
    }

    #[tokio::test]
    async fn one_lookup_per_title_reconciles_edits_and_preserves_partial_results() {
        let mut s = queue();
        let revision = s.queue.revision;
        let ids = titles(s.queue.rows());
        let (generation, _cancel) = s.inventory.begin(ids.len());
        let state = Arc::new(Mutex::new(s));
        let calls = Mutex::new(Vec::new());
        let refs = (&state, &calls);
        let out = collect(&state, &ids, revision, generation, false, |id| async move {
            let (state, calls) = refs;
            calls.lock().unwrap().push(id.to_owned());
            match id {
                "TEST00001" => {
                    let mut s = state.try_lock().expect("no guard across lookup");
                    s.queue.edit(Edit::Remove(vec![3])).unwrap();
                    s.queue.edit(Edit::Move { id: 5, target: 1 }).unwrap();
                    Lookup::Present {
                        bytes: Some(15444041728),
                    }
                }
                "TEST00003" => Lookup::Unknown(Fault::Timeout),
                "TEST00004" => Lookup::NotPresent,
                _ => panic!("removed or unrequested title"),
            }
        })
        .await
        .unwrap();
        assert_eq!(
            *calls.lock().unwrap(),
            ["TEST00001", "TEST00003", "TEST00004"]
        );
        let mut s = state.lock().unwrap();
        s.inventory.finish(generation, out);
        let snapshot = s.inventory.snapshot(None);
        let results = snapshot.results.unwrap();
        assert_eq!(
            results["TEST00001"],
            Presence::Present {
                bytes: Some("15444041728".into())
            }
        );
        assert_eq!(results["TEST00003"], Presence::Unknown);
        assert_eq!(results["TEST00004"], Presence::Absent);
        assert!(snapshot.checked.is_some());
        assert!(
            s.inventory
                .snapshot(Some(snapshot.revision))
                .results
                .is_none()
        );
        s.queue.edit(Edit::Remove(vec![1])).unwrap();
        assert_eq!(s.inventory.results, results);
        assert!(
            !serde_json::to_string(&s.prefs)
                .unwrap()
                .contains("TEST00001")
        );
    }

    #[test]
    fn cancellation_and_invalidation_discard_late_replies() {
        let mut cache = Inventory::default();
        let data = Results::from([("TEST00001".to_owned(), Presence::Absent)]);
        let (old, mut rx) = cache.begin(1);
        cache.reset(Phase::Cancelled);
        assert_eq!(rx.try_recv(), Ok(()));
        cache.finish(old, data.clone());
        assert_eq!(cache.phase, Phase::Cancelled);
        assert!(cache.results.is_empty());
        let (current, _rx) = cache.begin(1);
        cache.finish(old, data.clone());
        assert!(cache.results.is_empty());
        cache.finish(current, data.clone());
        assert_eq!(cache.results, data);
        cache.invalidate();
        cache.finish(current, data);
        assert_eq!(cache.phase, Phase::Stale);
        assert!(cache.results.is_empty() && cache.checked.is_none());
    }

    #[test]
    fn changes_to_each_destination_field_clear_session() {
        for field in 0..4 {
            let mut s = queue();
            let (generation, _rx) = s.inventory.begin(1);
            s.inventory.finish(
                generation,
                Results::from([("TEST00001".into(), Presence::Absent)]),
            );
            let mut next = s.prefs.settings.clone();
            next.notify = !next.notify;
            s.receiver_changed(&next);
            assert_eq!(s.inventory.phase, Phase::Completed);
            match field {
                0 => next.local = "192.168.1.11".into(),
                1 => next.ip = "192.168.1.21".into(),
                2 => next.port += 1,
                _ => next.profile = Profile::Classic,
            }
            s.receiver_changed(&next);
            assert!(s.verified.is_none());
            assert!(s.inventory.results.is_empty());
            assert_eq!(s.inventory.phase, Phase::Stale);
        }
    }
}
