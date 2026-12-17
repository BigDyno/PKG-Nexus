use super::*;
use crate::persistence::{Persistence, Storage};
use nexus_engine::queue::persistence::{AttemptPhase, Destination};
use pkg_nexus::queue_store::Store;
use tempfile::TempDir;

fn root(d: &TempDir) -> PathBuf {
    d.path().join("local.pkgnexus.desktop")
}
fn file(d: &TempDir, i: u64) -> PathBuf {
    d.path().join(format!("{i}.pkg"))
}
fn seed() -> (TempDir, Queue) {
    let dir = tempfile::tempdir().unwrap();
    let mut queue = Queue::default();
    for i in 1..=4 {
        let mut bytes = [0u8; 2048];
        bytes[..4].copy_from_slice(b"\x7fCNT");
        bytes[19] = 1;
        bytes[26] = 5;
        bytes[64..100]
            .copy_from_slice(format!("IV0000-TEST0000{i}_00-0123456789ABCDEF").as_bytes());
        bytes[0x430..0x438].copy_from_slice(&2048u64.to_be_bytes());
        fs::write(file(&dir, i), bytes).unwrap();
        queue
            .append(vec![PackageRef::inspect(&file(&dir, i)).unwrap()])
            .unwrap();
    }
    queue.edit(Edit::Move { id: 3, target: 1 }).unwrap();
    queue.edit(Edit::Remove(vec![4])).unwrap();
    (dir, queue)
}
fn prior() -> Attempt {
    Attempt {
        number: 1,
        phase: AttemptPhase::Accepted,
        task_id: Some(57),
        submitted_at_ms: 123,
        total: None,
        received: None,
        destination: Destination {
            profile: Profile::Classic,
            local: "192.168.1.10".parse().unwrap(),
            remote: "192.168.1.20".parse().unwrap(),
            port: 12800,
        },
    }
}
fn record(d: &TempDir, q: &Queue, attempt: impl FnMut(u64) -> Option<Attempt>) {
    Store::application(&root(d))
        .unwrap()
        .save(&Snapshot::capture(q, 7, attempt).unwrap())
        .unwrap();
}
fn open(d: &TempDir) -> (Shared, Recovery) {
    let (persistence, queue) = Persistence::start(&root(d));
    assert_eq!(persistence.status(), Storage::Review);
    assert!(queue.is_empty());
    let r = persistence.review.clone().unwrap();
    let model = Model {
        persistence,
        queue,
        ..Default::default()
    };
    (Arc::new(Mutex::new(model)), r)
}
fn decide(r: &Recovery, choices: [Choice; 3]) -> Decision {
    Decision {
        revision: r.revision,
        backup: false,
        discard: false,
        choices: [3, 1, 2].into_iter().zip(choices).collect(),
    }
}
#[tokio::test]
async fn clean_session_batch_restore_preserves_order_and_requires_start() {
    let (d, q) = seed();
    let (mut p, _) = Persistence::start(&root(&d));
    p.changed(&q).unwrap();
    assert!(p.shutdown());
    let (s, mut r) = open(&d);
    assert!(Store::application(&root(&d)).is_err());
    let details = r.details(false);
    assert!(!details.remaining.unwrap().ready);
    assert_eq!(details.total, "6144");
    assert!(
        details
            .rows
            .iter()
            .all(|row| row.source == SourceState::Unchecked)
    );
    let stale = decide(&r, [Choice::Queue; 3]);
    assert!(r.plan(decide(&r, [Choice::Queue; 3])).is_err());
    r.authorize(false, None, d.path()).unwrap();
    assert!(r.plan(stale).is_err());
    assert!(r.details(false).remaining.unwrap().ready);
    assert!(
        r.details(false)
            .rows
            .iter()
            .all(|row| row.source == SourceState::Ready)
    );
    let plan = r.plan(decide(&r, [Choice::Queue; 3])).unwrap();
    assert!(plan.warning.is_none());
    s.lock().unwrap().prefs.settings.automatic = true;
    install_candidate(&s, plan).await.unwrap();
    assert!(Store::application(&root(&d)).is_err());
    {
        let m = s.lock().unwrap();
        assert_eq!(m.queue.states().map(|r| r.0).collect::<Vec<_>>(), [3, 1, 2]);
        assert!(m.queue.active.is_none() && m.queue.blocked.is_none() && !m.queue.paused);
        assert!(m.config.is_none() && m.session.is_none() && m.verified.is_none());
        assert!(m.persistence.attempts.is_empty() && m.retry_authorized.is_empty());
    }
    assert!(shutdown(&s).await);
    let disk = Snapshot::decode(&fs::read(root(&d).join("queue.json")).unwrap()).unwrap();
    assert_eq!((disk.generation(), disk.last_id()), (2, 4));
}

#[tokio::test]
async fn interrupted_and_pending_tasks_require_individual_dispositions() {
    let (d, mut q) = seed();
    q.begin(q.revision, false).unwrap();
    record(&d, &q, |id| if id != 2 { Some(prior()) } else { None });
    let (s, mut r) = open(&d);
    let rows = r.details(false).rows;
    assert!(r.details(false).remaining.is_none());
    assert_eq!(rows[0].evidence, "Interrupted transfer");
    assert_eq!(rows[1].status, Status::Pending);
    assert_eq!(rows[1].task, Some(57));
    assert!(!rows[1].pending);
    r.authorize(false, None, d.path()).unwrap();
    assert!(
        r.plan(decide(&r, [Choice::Verify, Choice::Queue, Choice::Skip]))
            .is_err()
    );
    assert!(
        r.plan(decide(&r, [Choice::Keep, Choice::Retry, Choice::Skip]))
            .is_err()
    );
    let plan = r
        .plan(decide(&r, [Choice::Verify, Choice::Retry, Choice::Skip]))
        .unwrap();
    assert!(plan.warning.as_ref().unwrap().contains("duplicate"));
    assert_eq!(plan.retry, HashSet::from([1]));
    assert!(plan.queue.preview_source(3).is_none());
    assert!(plan.queue.preview_source(2).is_none());
    install_candidate(&s, plan).await.unwrap();
    {
        let mut model = s.lock().unwrap();
        assert!(model.queue.active.is_none() && model.queue.blocked.is_none());
        assert_eq!(model.queue.rows()[0].status, Status::UserVerified);
        assert_eq!(model.queue.next_pending(), Some(1));
        assert_eq!(model.persistence.attempts[&1].destination.port, 12800);
        let mut target = model.prefs.settings.clone();
        target.ip = "192.168.1.99".into();
        target.local = "192.168.1.10".into();
        target.port = 12801;
        let rev = model.queue.revision;
        assert!(matches!(
            model.begin(target.clone(), rev, false),
            Err(Fault::Unverified)
        ));
        model.prefs.settings = target.clone();
        model.retry_authorized.clear();
        assert!(matches!(model.begin(target, rev, false), Err(Fault::Busy)));
    }
    assert!(shutdown(&s).await);
    let (s, r) = open(&d);
    assert_eq!(r.details(false).rows[0].status, Status::UserVerified);
    assert!(!r.details(false).rows[1].pending);
    assert!(shutdown(&s).await);
}

#[tokio::test]
async fn completed_missing_package_needs_no_file_and_failed_task_stays_distinct() {
    let (d, mut q) = seed();
    q.begin(q.revision, false).unwrap();
    q.update(Report {
        stage: Stage::ReportedComplete,
        ..Default::default()
    });
    q.begin(q.revision, true).unwrap();
    q.update(Report {
        stage: Stage::Failed,
        fault: Some(Fault::ConsoleError(nexus_engine::RpiCode(7))),
        ..Default::default()
    });
    record(&d, &q, |_| None);
    fs::remove_file(file(&d, 3)).unwrap();
    let (s, r) = open(&d);
    let rows = r.details(false).rows;
    assert!(rows[0].settled);
    assert_eq!(rows[1].evidence, "Receiver failure");
    let plan = r
        .plan(decide(&r, [Choice::Keep, Choice::Skip, Choice::Remove]))
        .unwrap();
    install_candidate(&s, plan).await.unwrap();
    assert!(s.lock().unwrap().queue.preview_source(3).is_none());
    assert!(shutdown(&s).await);
    let saved = disk(&d, "queue.json");
    assert_eq!(saved.items().len(), 2);
    assert_eq!(saved.items()[0].status, Status::ReportedComplete);
    assert_empty_start(&d, 9);
}

#[tokio::test]
async fn missing_moved_changed_inaccessible_and_mismatched_sources() {
    let (d, q) = seed();
    record(&d, &q, |_| None);
    let (s, mut r) = open(&d);
    let moved = d.path().join("moved.pkg");
    fs::rename(file(&d, 3), &moved).unwrap();
    let mut bytes = fs::read(file(&d, 2)).unwrap();
    bytes[160] = 1;
    fs::write(file(&d, 2), bytes).unwrap();
    #[cfg(windows)]
    let lock = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::File::options()
            .read(true)
            .share_mode(0)
            .open(file(&d, 1))
            .unwrap()
    };
    r.authorize(false, None, d.path()).unwrap();
    let rows = r.details(false).rows;
    assert_eq!(rows[0].source, SourceState::Missing);
    assert!(!r.details(false).remaining.unwrap().ready);
    #[cfg(windows)]
    {
        assert_eq!(rows[1].source, SourceState::Inaccessible);
        drop(lock);
    }
    assert_eq!(rows[2].source, SourceState::Changed);
    r.authorize(false, Some(3), &file(&d, 2)).unwrap();
    assert_eq!(r.details(false).rows[0].source, SourceState::Mismatch);
    r.authorize(false, Some(3), &moved).unwrap();
    #[cfg(windows)]
    assert_eq!(r.details(false).rows[0].source, SourceState::Moved);
    r.authorize(false, Some(1), &file(&d, 1)).unwrap();
    assert!(!r.details(false).remaining.unwrap().ready);
    let plan = r.plan(decide(&r, [Choice::Queue; 3])).unwrap();
    assert!(plan.warning.as_ref().unwrap().contains("changed"));
    assert_eq!(plan.queue.preview_source(3).unwrap().source_path(), moved);
    fs::remove_file(&moved).unwrap();
    assert!(plan.confirm(|_| true).is_err());
    assert!(s.lock().unwrap().queue.is_empty());
    assert!(shutdown(&s).await);
}

#[tokio::test]
async fn backup_needs_explicit_choices_and_discards_never_promote_it() {
    let (d, q) = seed();
    record(&d, &q, |_| None);
    let dir = root(&d);
    fs::rename(dir.join("queue.json"), dir.join("queue.json.bak")).unwrap();
    fs::write(dir.join("queue.json"), b"bad").unwrap();
    let (s, mut r) = open(&d);
    assert!(r.details(false).rows.is_empty());
    r.authorize(true, None, d.path()).unwrap();
    let mut decision = decide(&r, [Choice::Queue; 3]);
    decision.backup = true;
    assert!(r.plan(decision).is_err());
    let mut decision = decide(&r, [Choice::Skip; 3]);
    decision.discard = true;
    let discard = r.plan(decision).unwrap();
    assert!(
        discard
            .warning
            .as_ref()
            .unwrap()
            .contains("does not cancel")
    );
    install_candidate(&s, discard).await.unwrap();
    assert!(s.lock().unwrap().queue.is_empty());
    assert!(shutdown(&s).await);
    let (p, mut queue) = Persistence::start(&dir);
    assert_eq!(p.status(), Storage::Ready);
    queue
        .append(vec![PackageRef::inspect(&file(&d, 1)).unwrap()])
        .unwrap();
    assert_eq!(queue.next_pending(), Some(5));
    assert!(p.shutdown());
}

#[tokio::test]
async fn changed_evidence_fails_restore_and_retains_exclusive_ownership() {
    let (d, q) = seed();
    record(&d, &q, |_| None);
    let (s, mut r) = open(&d);
    r.authorize(false, None, d.path()).unwrap();
    let plan = r.plan(decide(&r, [Choice::Queue; 3])).unwrap();
    let path = root(&d).join("queue.json");
    fs::write(&path, b"modified").unwrap();
    assert!(install_candidate(&s, plan).await.is_err());
    assert_eq!(s.lock().unwrap().persistence.status(), Storage::Uncertain);
    assert!(s.lock().unwrap().queue.is_empty());
    assert_eq!(fs::read(&path).unwrap(), b"modified");
    assert!(Store::application(&root(&d)).is_err());
    assert!(!shutdown(&s).await);
}

#[tokio::test]
async fn older_task_evidence_blocks_a_clean_pending_label() {
    let (d, q) = seed();
    record(&d, &q, |id| (id == 3).then(prior));
    Store::application(&root(&d))
        .unwrap()
        .save(&Snapshot::capture(&q, 8, |_| None).unwrap())
        .unwrap();
    let (s, mut r) = open(&d);
    let rows = r.details(false).rows;
    assert!(!rows[0].pending);
    assert!(r.details(false).remaining.is_none());
    assert_eq!(rows[0].task, Some(57));
    r.authorize(false, None, d.path()).unwrap();
    assert!(r.plan(decide(&r, [Choice::Queue; 3])).is_err());
    let plan = r
        .plan(decide(&r, [Choice::Retry, Choice::Queue, Choice::Queue]))
        .unwrap();
    assert_eq!(plan.attempts[&3].task_id, Some(57));
    assert!(plan.archive);
    assert_eq!(plan.queue.rows()[0].status, Status::RetryPending);
    assert!(plan.warning.unwrap().contains("duplicate"));
    assert!(shutdown(&s).await);
}

#[cfg(windows)]
#[tokio::test]
async fn failed_primary_replacement_never_publishes_candidate() {
    use std::os::windows::fs::OpenOptionsExt;
    let (d, q) = seed();
    record(&d, &q, |_| None);
    let (s, mut r) = open(&d);
    r.authorize(false, None, d.path()).unwrap();
    let plan = r.plan(decide(&r, [Choice::Queue; 3])).unwrap();
    let path = root(&d).join("queue.json");
    let guard = fs::File::options()
        .read(true)
        .share_mode(1)
        .open(&path)
        .unwrap();
    assert!(install_candidate(&s, plan).await.is_err());
    drop(guard);
    assert_eq!(
        Snapshot::decode(&fs::read(path).unwrap())
            .unwrap()
            .generation(),
        7
    );
    assert_eq!(s.lock().unwrap().persistence.status(), Storage::Uncertain);
    assert!(s.lock().unwrap().queue.is_empty());
    assert!(Store::application(&root(&d)).is_err());
    assert!(!shutdown(&s).await);
}

#[tokio::test]
async fn backup_retry_needs_confirmation_and_grant_is_lost_on_restart() {
    let (d, q) = seed();
    record(&d, &q, |_| None);
    let dir = root(&d);
    fs::rename(dir.join("queue.json"), dir.join("queue.json.bak")).unwrap();
    fs::write(dir.join("queue.json"), b"damaged").unwrap();
    let (s, mut r) = open(&d);
    r.authorize(true, Some(3), &file(&d, 3)).unwrap();
    let plan = || {
        let mut decision = decide(&r, [Choice::Retry, Choice::Remove, Choice::Skip]);
        decision.backup = true;
        r.plan(decision).unwrap()
    };
    assert!(matches!(plan().confirm(|_| false), Err(Fault::Cancelled)));
    assert_eq!(fs::read(dir.join("queue.json")).unwrap(), b"damaged");
    assert!(s.lock().unwrap().queue.is_empty());
    let accepted = plan()
        .confirm(|warning| warning.contains("backup") && warning.contains("duplicate"))
        .unwrap();
    install_candidate(&s, accepted).await.unwrap();
    assert_eq!(s.lock().unwrap().retry_authorized, HashSet::from([3]));
    assert!(s.lock().unwrap().queue.active.is_none());
    assert!(shutdown(&s).await);
    let (s, mut r) = open(&d);
    assert_eq!(r.slots.limits(), (8, 4));
    assert!(s.lock().unwrap().retry_authorized.is_empty());
    assert_eq!(r.details(false).rows[0].status, Status::RetryPending);
    assert!(!r.details(false).rows[0].pending);
    r.authorize(false, Some(3), &file(&d, 3)).unwrap();
    assert!(
        r.plan(Decision {
            revision: r.revision,
            backup: false,
            discard: false,
            choices: vec![(3, Choice::Queue), (2, Choice::Keep)],
        })
        .is_err()
    );
    assert!(shutdown(&s).await);
}

fn disk(d: &TempDir, slot: &str) -> Snapshot {
    Snapshot::decode(&fs::read(root(d).join(slot)).unwrap()).unwrap()
}

fn assert_empty_start(d: &TempDir, generation: u64) {
    let (p, mut q) = Persistence::start(&root(d));
    assert_eq!(p.status(), Storage::Ready);
    assert!(q.is_empty() && p.review.is_none() && p.attempts.is_empty());
    assert!(Store::application(&root(d)).is_err());
    let primary = disk(d, "queue.json");
    assert_eq!(primary, disk(d, "queue.json.bak"));
    assert_eq!((primary.generation(), primary.last_id()), (generation, 4));
    assert!(primary.items().is_empty());
    assert!(!fs::read_dir(root(d)).unwrap().any(|entry| {
        entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("queue-history-")
    }));
    q.append(vec![PackageRef::inspect(&file(d, 4)).unwrap()])
        .unwrap();
    assert_eq!(q.next_pending(), Some(5));
    assert!(p.shutdown());
}

fn history(q: &Queue, states: [Status; 3]) -> Queue {
    let snapshot = Snapshot::capture(q, 1, |_| None).unwrap();
    let mut out = Queue::empty_after(snapshot.last_id());
    for (r, status) in snapshot.items().iter().zip(states) {
        out.push_reviewed(
            r,
            status,
            if status == Status::Pending {
                q.preview_source(r.id)
            } else {
                None
            },
        )
        .unwrap();
    }
    out
}

#[test]
fn completed_skipped_and_verified_start_empty_without_source_access_or_archives() {
    for status in [
        Status::ReportedComplete,
        Status::Skipped,
        Status::UserVerified,
    ] {
        let (d, q) = seed();
        record(&d, &history(&q, [status; 3]), |_| None);
        for id in 1..=3 {
            fs::remove_file(file(&d, id)).unwrap();
        }
        assert_empty_start(&d, 8);
        // A second empty startup must not consume another generation.
        assert_empty_start(&d, 8);
    }
}

#[tokio::test]
async fn mixed_banner_counts_only_pending_and_restores_with_one_folder() {
    for status in [
        Status::ReportedComplete,
        Status::Skipped,
        Status::UserVerified,
    ] {
        let (d, q) = seed();
        record(
            &d,
            &history(&q, [status, Status::Pending, Status::Pending]),
            |_| None,
        );
        fs::remove_file(file(&d, 3)).unwrap();
        let (s, mut r) = open(&d);
        let work = r.details(false).remaining.unwrap();
        assert_eq!(
            (work.count, work.bytes.as_str(), work.ready),
            (2, "4096", false)
        );
        r.authorize(false, None, d.path()).unwrap();
        assert!(r.details(false).remaining.unwrap().ready);
        let candidate = r
            .plan(decide(&r, [Choice::Keep, Choice::Queue, Choice::Queue]))
            .unwrap()
            .confirm(|_| panic!("clean batch prompted twice"))
            .unwrap();
        install_candidate(&s, candidate).await.unwrap();
        {
            let model = s.lock().unwrap();
            assert_eq!(model.queue.next_pending(), Some(1));
            assert!(model.queue.preview_source(3).is_none());
            assert!(model.queue.active.is_none() && model.session.is_none());
        }
        assert!(shutdown(&s).await);
    }
}

fn terminal_pair(d: &TempDir, mut q: Queue, current: Option<Attempt>) {
    q.edit(Edit::Remove(vec![1, 2])).unwrap();
    q.begin(q.revision, false).unwrap();
    record(d, &q, |_| Some(prior()));
    q.update(Report {
        stage: Stage::ReportedComplete,
        task_id: Some(57),
        ..Default::default()
    });
    Store::application(&root(d))
        .unwrap()
        .save(&Snapshot::capture(&q, 8, |_| current.clone()).unwrap())
        .unwrap();
}

#[test]
fn durable_terminal_supersedes_its_accepted_backup_only() {
    let (d, q) = seed();
    let completed = Attempt {
        phase: AttemptPhase::Draining,
        ..prior()
    };
    terminal_pair(&d, q, Some(completed.clone()));
    assert_empty_start(&d, 9);
    for conflicting in [
        None,
        Some(prior()),
        Some(Attempt {
            task_id: Some(99),
            ..completed.clone()
        }),
        Some(Attempt {
            number: 2,
            ..completed.clone()
        }),
        Some(Attempt {
            destination: Destination {
                port: 12801,
                ..prior().destination
            },
            ..completed.clone()
        }),
    ] {
        let (d, q) = seed();
        terminal_pair(&d, q, conflicting);
        let (p, empty) = Persistence::start(&root(&d));
        assert_eq!(p.status(), Storage::Review);
        assert!(empty.is_empty() && p.review.as_ref().unwrap().remaining().is_none());
        assert_eq!(disk(&d, "queue.json").generation(), 8);
        assert_eq!(disk(&d, "queue.json.bak").generation(), 7);
        assert!(p.shutdown());
    }
}

#[tokio::test]
async fn unresolved_evidence_prevents_silent_cleanup_and_startup_activity() {
    let (d, q) = seed();
    record(&d, &history(&q, [Status::Skipped; 3]), |id| {
        (id == 1).then(|| Attempt {
            phase: AttemptPhase::SubmissionUnknown,
            task_id: None,
            ..prior()
        })
    });
    let before = fs::read(root(&d).join("queue.json")).unwrap();
    let (s, r) = open(&d);
    assert!(r.remaining().is_none());
    assert!(
        r.details(false)
            .rows
            .iter()
            .all(|row| row.source == SourceState::Unchecked)
    );
    {
        let mut m = s.lock().unwrap();
        assert!(m.take_auto(std::time::Instant::now()).is_none());
        assert!(m.session.is_none() && m.config.is_none() && m.verified.is_none());
        assert!(m.queue.preview_source(1).is_none() && m.retry_authorized.is_empty());
    }
    assert!(shutdown(&s).await);
    assert_eq!(fs::read(root(&d).join("queue.json")).unwrap(), before);
}

#[tokio::test]
async fn clean_discard_requires_consent_and_leaves_a_usable_queue() {
    let (d, q) = seed();
    record(&d, &q, |_| None);
    let (s, r) = open(&d);
    let discard = || {
        r.plan(Decision {
            revision: 0,
            backup: false,
            discard: true,
            choices: vec![],
        })
        .unwrap()
    };
    assert!(matches!(
        discard().confirm(|_| false),
        Err(Fault::Cancelled)
    ));
    assert_eq!(disk(&d, "queue.json").generation(), 7);
    install_candidate(&s, discard().confirm(|_| true).unwrap())
        .await
        .unwrap();
    assert!(s.lock().unwrap().persistence.allow_edit().is_ok());
    assert!(s.lock().unwrap().queue.is_empty());
    assert!(shutdown(&s).await);
    assert_empty_start(&d, 8);
}

#[cfg(windows)]
#[test]
fn interrupted_cleanup_keeps_lock_and_blocks_old_primary_on_restart() {
    use std::os::windows::fs::OpenOptionsExt;
    let (d, q) = seed();
    record(&d, &history(&q, [Status::ReportedComplete; 3]), |_| None);
    let guard = fs::File::options()
        .read(true)
        .share_mode(1)
        .open(root(&d).join("queue.json"))
        .unwrap();
    let (p, empty) = Persistence::start(&root(&d));
    assert_eq!(p.status(), Storage::Uncertain);
    assert!(empty.is_empty() && p.writable().is_err());
    assert!(Store::application(&root(&d)).is_err());
    assert_eq!(disk(&d, "queue.json").generation(), 7);
    assert!(disk(&d, "queue.json.bak").items().is_empty());
    assert!(!p.shutdown());
    drop(guard);
    let (p, empty) = Persistence::start(&root(&d));
    assert_eq!(p.status(), Storage::Review);
    let review = p.review.as_ref().unwrap();
    assert!(empty.is_empty() && review.remaining().is_none());
    assert!(review.details(false).repair);
    assert_eq!(disk(&d, "queue.json.bak").generation(), 8);
    assert!(p.shutdown());
}
