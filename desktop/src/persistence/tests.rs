use super::*;
use crate::execution::drive;
use nexus_engine::{
    Package, PackageRef,
    queue::{Status, persistence::AttemptPhase},
};
use std::{
    fs,
    time::{Duration, Instant},
};
use tempfile::TempDir;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

fn package(dir: &Path, i: usize) -> PackageRef {
    let path = dir.join(format!("row-{i}.pkg"));
    let mut data = [0; 2048];
    data[..4].copy_from_slice(b"\x7fCNT");
    data[19] = 1;
    data[26] = 5;
    data[64..100].copy_from_slice(b"IV0000-TEST00001_00-0123456789ABCDEF");
    data[0x430..0x438].copy_from_slice(&2048u64.to_be_bytes());
    fs::write(&path, data).unwrap();
    PackageRef::inspect(&path).unwrap()
}

fn root(d: &TempDir) -> PathBuf {
    d.path().join("local.pkgnexus.desktop")
}
fn read(dir: &Path) -> Snapshot {
    Snapshot::decode(&fs::read(dir.join("queue.json")).unwrap()).unwrap()
}
fn save(store: &mut Store, s: &Snapshot) -> std::result::Result<u64, ()> {
    store.save(s).unwrap();
    Ok(s.generation())
}
fn fixture(
    automatic: bool,
    writer: impl FnMut(&mut Store, &Snapshot) -> std::result::Result<u64, ()> + Send + 'static,
) -> (TempDir, Shared) {
    let d = tempfile::tempdir().unwrap();
    let (persistence, mut queue) = Persistence::spawn(root(&d), writer);
    assert_eq!(persistence.status(), Storage::Ready);
    queue
        .append(vec![package(d.path(), 1), package(d.path(), 2)])
        .unwrap();
    let mut s = Model {
        persistence,
        queue,
        ..Default::default()
    };
    let conf = &mut s.prefs.settings;
    conf.automatic = automatic;
    conf.local = "192.168.1.10".into();
    conf.ip = "192.168.1.20".into();
    (d, Arc::new(Mutex::new(s)))
}

fn begin(shared: &Shared, confirm: bool) -> Result<execution::Job> {
    let mut s = shared.lock().unwrap();
    let config = s.prefs.settings.clone();
    let rev = s.queue.revision;
    s.begin(config, rev, confirm)
}

// Exercise the real desktop driver and disk writer, substituting a loopback
// transport at the engine boundary. No private LAN endpoint is opened.
#[derive(Clone, Default)]
struct Mock(Arc<AtomicU64>);

fn enable_summary(d: &TempDir, s: &Shared) {
    let mut model = s.lock().unwrap();
    model.advance_log = crate::advance_log::Log::new(&root(d).join("diagnostic.log"));
    model.prefs.settings.diagnostics = true;
}

fn summary(d: &TempDir) -> String {
    let file = fs::read_dir(root(d))
        .unwrap()
        .flatten()
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("auto-advance-")
        })
        .unwrap();
    fs::read_to_string(file.path()).unwrap()
}

#[tokio::test]
async fn separate_anonymous_summaries_follow_actual_desktop_decision() {
    for auto in [false, true] {
        let (d, s) = fixture(auto, save);
        enable_summary(&d, &s);
        let mock = Mock::default();
        mock.start(&s, false).await.unwrap();
        if !auto {
            assert_eq!(mock.count(), 1);
            mock.start(&s, true).await.unwrap();
        }
        assert!(shutdown(&s).await);
        let log = summary(&d);
        assert_eq!(log.matches("attempt=").count(), 2);
        assert_eq!(log.contains("desktop=next_intent"), auto);
        assert_eq!(log.contains("manual_mode"), !auto);
        assert!(log.contains("no_remaining_packages"));
        for forbidden in ["row-", ".pkg", "IV0000", "192.168", "task_id", "http://"] {
            assert!(!log.contains(forbidden));
        }
    }
}

#[tokio::test]
async fn summaries_cannot_override_engine_veto_or_storage_failure() {
    for fail in [false, true] {
        let (d, s) = fixture(true, move |store, snapshot| {
            if fail && snapshot.generation() == 3 {
                Err(())
            } else {
                save(store, snapshot)
            }
        });
        enable_summary(&d, &s);
        let mock = Mock::default();
        let job = begin(&s, false).unwrap();
        let (_stop, close) = oneshot::channel();
        drive(s.clone(), job, close, |shared, package, _, _, _, _| {
            let mock = mock.clone();
            async move {
                let mut r = mock.submit(shared, package).await;
                r.advance = fail;
                r
            }
        })
        .await;
        assert_eq!(mock.count(), 1);
        let _ = shutdown(&s).await;
        let log = summary(&d);
        assert!(log.contains(if fail {
            "terminal_persistence_failure"
        } else {
            "engine_withheld"
        }));
        assert!(!log.contains("desktop=next_intent"));
    }
}
impl Mock {
    fn count(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
    async fn submit(self, shared: Shared, package: Package) -> Report {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        let (mut peer, _) = listener.accept().await.unwrap();
        let post = b"POST /api/install HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\n\r\n";
        client.write_all(post).await.unwrap();
        let mut request = vec![0; post.len()];
        peer.read_exact(&mut request).await.unwrap();
        assert_eq!(request, post);
        let id = self.0.fetch_add(1, Ordering::SeqCst) + 31;
        let mut s = shared.lock().unwrap();
        assert_eq!(s.persistence.status(), Storage::Ready);
        assert_eq!(package.metadata().size, 2048);
        let r = Report {
            task_id: Some(id),
            stage: Stage::Waiting,
            ..Default::default()
        };
        s.observe(r);
        let generation = s.persistence.generation;
        for _ in 0..20 {
            s.observe(Report {
                stage: Stage::Tracking,
                ..r
            });
        }
        assert_eq!(generation, s.persistence.generation);
        Report {
            stage: Stage::ReportedComplete,
            advance: true,
            ..r
        }
    }

    fn start(&self, shared: &Shared, confirm: bool) -> tokio::task::JoinHandle<()> {
        let job = begin(shared, confirm).unwrap();
        let shared = shared.clone();
        let mock = self.clone();
        let (stop, close) = oneshot::channel();
        let (finished, done) = oneshot::channel();
        shared.lock().unwrap().session = Some((stop, done));
        tokio::spawn(async move {
            drive(shared, job, close, move |shared, package, _, _, _, _| {
                mock.clone().submit(shared, package)
            })
            .await;
            let _ = finished.send(());
        })
    }
}

struct Gate {
    entered: oneshot::Receiver<()>,
    release: SyncSender<()>,
}
fn gated(at: u64, automatic: bool) -> (TempDir, Shared, Gate) {
    let (enter, entered) = oneshot::channel();
    let mut enter = Some(enter);
    let (release, wait) = sync_channel(1);
    let (d, s) = fixture(automatic, move |store, s| {
        let result = save(store, s);
        if s.generation() == at {
            enter.take().unwrap().send(()).unwrap();
            wait.recv_timeout(Duration::from_secs(10)).unwrap();
        }
        result
    });
    (d, s, Gate { entered, release })
}

#[tokio::test]
async fn manual_and_automatic_each_wait_for_ack_even_after_visibility() {
    for automatic in [false, true] {
        for at in [1, 3, 4] {
            let (d, s, gate) = gated(at, automatic);
            let mock = Mock::default();
            let mut running = mock.start(&s, false);
            if at == 4 && !automatic {
                running.await.unwrap();
                running = mock.start(&s, true);
            }
            timeout(Duration::from_secs(10), gate.entered)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(mock.count(), if at == 1 { 0 } else { 1 });
            let disk = read(&root(&d));
            assert_eq!(disk.generation(), at);
            if at == 3 {
                assert!(begin(&s, true).is_err());
                assert_eq!(disk.items()[0].status, Status::ReportedComplete);
                assert_eq!(disk.items()[0].attempt.as_ref().unwrap().task_id, Some(31));
            } else {
                let attempt = disk.items()[usize::from(at == 4)].attempt.as_ref().unwrap();
                assert_eq!(attempt.phase, AttemptPhase::Intent);
                assert_eq!(attempt.destination.remote.to_string(), "192.168.1.20");
            }
            gate.release.send(()).unwrap();
            running.await.unwrap();
            if !automatic && at != 4 {
                mock.start(&s, true).await.unwrap();
            }
            assert_eq!(mock.count(), 2);
            assert_eq!(read(&root(&d)).generation(), 6);
            assert!(shutdown(&s).await);
        }
    }
}

#[tokio::test]
async fn faults_before_and_after_replace_and_wrong_ack_block_execution() {
    for profile in [
        nexus_engine::Profile::Rawblue,
        nexus_engine::Profile::Classic,
    ] {
        faults_before_and_after_replace_and_wrong_ack_block_execution_for(profile).await;
    }
}
async fn faults_before_and_after_replace_and_wrong_ack_block_execution_for(
    profile: nexus_engine::Profile,
) {
    for at in [1, 2, 3, 4] {
        for fault in 0..3 {
            let (d, s) = fixture(true, move |store, snapshot| {
                if snapshot.generation() != at {
                    return save(store, snapshot);
                }
                if fault == 0 {
                    return Err(());
                }
                store.save(snapshot).unwrap();
                if fault == 1 { Err(()) } else { Ok(at - 1) }
            });
            s.lock().unwrap().prefs.settings.profile = profile;
            let mock = Mock::default();
            mock.start(&s, false).await.unwrap();
            assert_eq!(mock.count(), if at == 1 { 0 } else { 1 });
            assert_eq!(s.lock().unwrap().persistence.status(), Storage::Uncertain);
            assert!(begin(&s, true).is_err());
            if at == 2 {
                assert_eq!(
                    s.lock().unwrap().queue.rows()[0].status,
                    Status::ReportedComplete
                );
            }
            if fault != 0 {
                assert_eq!(read(&root(&d)).generation(), at);
            }
            assert!(!shutdown(&s).await);
        }
    }
}

#[tokio::test]
async fn edits_cancel_stop_and_destination_changes_invalidate_waits() {
    for profile in [
        nexus_engine::Profile::Rawblue,
        nexus_engine::Profile::Classic,
    ] {
        edits_cancel_stop_and_destination_changes_invalidate_waits_for(profile).await;
    }
}
async fn edits_cancel_stop_and_destination_changes_invalidate_waits_for(
    profile: nexus_engine::Profile,
) {
    for at in [1, 3] {
        for change in 0..4 {
            let (d, s, gate) = gated(at, true);
            enable_summary(&d, &s);
            s.lock().unwrap().prefs.settings.profile = profile;
            let mock = Mock::default();
            let running = mock.start(&s, false);
            gate.entered.await.unwrap();
            {
                let mut m = s.try_lock().expect("no model lock during disk wait");
                match change {
                    0 => m.edit_queue(Edit::Remove(vec![2])).unwrap(),
                    1 => m.queue.stop_after(),
                    2 => m.prefs.settings.port += 1,
                    _ => m.cancel_transfer(1),
                }
            }
            gate.release.send(()).unwrap();
            running.await.unwrap();
            assert_eq!(mock.count(), if at == 1 { 0 } else { 1 });
            assert!(shutdown(&s).await);
            let log = summary(&d);
            assert!(
                log.contains(if change == 2 {
                    "destination_changed"
                } else {
                    "queue_revision_changed"
                }),
                "{log}"
            );
            assert!(!log.contains("desktop=next_intent"));
        }
    }
}

#[tokio::test]
async fn lost_worker_and_discarded_receipts_cannot_unlock_submission() {
    let (_d, s) = fixture(true, |_, _| panic!("simulated worker termination"));
    let mock = Mock::default();
    mock.start(&s, false).await.unwrap();
    assert_eq!(mock.count(), 0);
    assert_eq!(s.lock().unwrap().persistence.status(), Storage::Uncertain);
    assert!(!shutdown(&s).await);
    let (_d, s, gate) = gated(1, true);
    drop(begin(&s, false).unwrap());
    gate.entered.await.unwrap();
    gate.release.send(()).unwrap();
    assert!(!shutdown(&s).await);
}

#[tokio::test]
async fn bounded_edits_and_clean_shutdown_drain_immutable_generations() {
    let (d, s, gate) = gated(1, false);
    s.lock()
        .unwrap()
        .edit_queue(Edit::Move { id: 2, target: 1 })
        .unwrap();
    gate.entered.await.unwrap();
    {
        let mut m = s.lock().unwrap();
        m.edit_queue(Edit::Remove(vec![1])).unwrap();
        assert_eq!(m.edit_queue(Edit::Clear), Err(Fault::Busy));
        assert_eq!(m.persistence.generation, 2);
        assert_eq!(m.queue.rows().len(), 1);
    }
    assert_eq!(read(&root(&d)).items()[0].id, 2);
    let end = tokio::spawn({
        let s = s.clone();
        async move { shutdown(&s).await }
    });
    tokio::task::yield_now().await;
    assert!(!end.is_finished());
    gate.release.send(()).unwrap();
    assert!(end.await.unwrap());
    assert_eq!(read(&root(&d)).items().len(), 1);
    let old = Snapshot::decode(&fs::read(root(&d).join("queue.json.bak")).unwrap()).unwrap();
    assert_eq!(old.items().len(), 2);
}

#[tokio::test]
async fn exclusivity_and_nonempty_history_never_grant_a_new_queue() {
    let (d, s) = fixture(false, save);
    let path = root(&d);
    let (other, q) = Persistence::start(&path);
    assert_eq!(other.status(), Storage::Unavailable);
    assert!(q.is_empty() && other.writable().is_err());
    assert!(!path.join("queue.json").exists());
    s.lock()
        .unwrap()
        .insert(vec![package(d.path(), 3)])
        .unwrap();
    assert!(shutdown(&s).await);
    let old = fs::read(path.join("queue.json")).unwrap();
    fs::remove_file(d.path().join("row-3.pkg")).unwrap();
    let (mut restarted, q) = Persistence::start(&path);
    assert!(q.is_empty());
    assert_eq!(restarted.status(), Storage::Review);
    assert_eq!(restarted.changed(&q), Err(Fault::QueueStorage));
    assert_eq!(old, fs::read(path.join("queue.json")).unwrap());
    assert!(restarted.shutdown());
    fs::write(path.join("queue.json.bak"), &old).unwrap();
    for damaged in [b"{".as_slice(), br#"{"schema_version":2}"#] {
        fs::write(path.join("queue.json"), damaged).unwrap();
        let (review, _) = Persistence::start(&path);
        assert_eq!(review.status(), Storage::Review);
        assert!(review.shutdown());
        assert_eq!(fs::read(path.join("queue.json")).unwrap(), damaged);
        assert_eq!(old, fs::read(path.join("queue.json.bak")).unwrap());
    }
}

#[tokio::test]
async fn clear_preserves_serial_and_next_generation() {
    let (d, s) = fixture(false, save);
    let path = root(&d);
    s.lock().unwrap().edit_queue(Edit::Clear).unwrap();
    assert!(shutdown(&s).await);
    let (mut p, mut queue) = Persistence::start(&path);
    assert_eq!(p.generation, 1);
    queue.append(vec![package(d.path(), 5)]).unwrap();
    assert_eq!(queue.rows()[0].id, 3);
    p.changed(&queue).unwrap();
    assert!(p.shutdown());
    assert_eq!(read(&path).generation(), 2);
}

#[tokio::test]
async fn ambiguous_outcome_requires_explicit_retry_and_cannot_auto_advance() {
    let (d, s) = fixture(true, save);
    let job = begin(&s, false).unwrap();
    let (_stop, close) = oneshot::channel();
    drive(s.clone(), job, close, |_, _, _, _, _, _| async {
        Report {
            stage: Stage::Failed,
            fault: Some(Fault::UnknownSubmission),
            ..Default::default()
        }
    })
    .await;
    assert_eq!(
        read(&root(&d)).items()[0].attempt.as_ref().unwrap().phase,
        AttemptPhase::SubmissionUnknown
    );
    assert!(begin(&s, false).is_err());
    s.lock().unwrap().edit_queue(Edit::Retry(1)).unwrap();
    assert!(shutdown(&s).await);
    let disk = read(&root(&d));
    assert_eq!(disk.items()[0].status, Status::Pending);
    assert!(disk.items()[0].attempt.is_some());
    assert_eq!(Persistence::start(&root(&d)).0.status(), Storage::Review);
}

#[tokio::test]
async fn skip_and_retry_are_durable_and_progress_is_not_a_write() {
    let (d, s) = fixture(false, save);
    for action in [Edit::Retry(1), Edit::Skip(1)] {
        let job = begin(&s, false).unwrap();
        let (_stop, close) = oneshot::channel();
        drive(s.clone(), job, close, |_, _, _, _, _, _| async {
            Report {
                stage: Stage::Failed,
                fault: Some(Fault::Rejected),
                ..Default::default()
            }
        })
        .await;
        s.lock().unwrap().edit_queue(action).unwrap();
    }
    assert!(shutdown(&s).await);
    let disk = read(&root(&d));
    assert_eq!(disk.items()[0].status, Status::Skipped);
    assert_eq!(disk.items()[0].attempt.as_ref().unwrap().number, 2);
    assert_eq!(disk.generation(), 6);
}

#[tokio::test]
async fn shutdown_during_transfer_preserves_accepted_evidence() {
    let (d, s) = fixture(true, save);
    enable_summary(&d, &s);
    let job = begin(&s, false).unwrap();
    let (stop, close) = oneshot::channel();
    let (finished, done) = oneshot::channel();
    s.lock().unwrap().session = Some((stop, done));
    let (accepted, wait) = tokio::sync::watch::channel(false);
    let runner = s.clone();
    let task = tokio::spawn(async move {
        drive(runner, job, close, move |shared, _, _, _, _, _| {
            shared.lock().unwrap().observe(Report {
                stage: Stage::Waiting,
                task_id: Some(77),
                ..Report::default()
            });
            accepted.send(true).unwrap();
            std::future::pending()
        })
        .await;
        finished.send(()).unwrap();
    });
    let mut wait = wait;
    wait.changed().await.unwrap();
    assert!(shutdown(&s).await);
    task.await.unwrap();
    let log = summary(&d);
    assert!(log.contains("engine=interrupted") && log.contains("closing"));
    let disk = read(&root(&d));
    assert_eq!(disk.active(), Some(1));
    assert_eq!(disk.items()[0].attempt.as_ref().unwrap().task_id, Some(77));
    assert_eq!(Persistence::start(&root(&d)).0.status(), Storage::Review);
}

#[test]
fn generation_exhaustion_and_unsafe_directories_fail_closed() {
    let d = tempfile::tempdir().unwrap();
    let dir = root(&d);
    let (mut p, q) = Persistence::start(&dir);
    p.generation = u64::MAX;
    assert_eq!(p.changed(&q), Err(Fault::QueueStorage));
    assert_eq!(p.status(), Storage::Uncertain);
    assert!(!p.shutdown());
    assert!(Store::application(&d.path().join("other")).is_err());
    #[cfg(windows)]
    assert!(
        Store::application(Path::new(r"\\offline.invalid\share\local.pkgnexus.desktop")).is_err()
    );
    #[cfg(windows)]
    {
        let held = Store::application(&dir).unwrap();
        assert!(fs::rename(&dir, d.path().join("replaced")).is_err());
        drop(held);
    }
}

#[tokio::test]
async fn acceptance_failure_does_not_cancel_the_running_transfer() {
    let (dir, s) = fixture(true, |store, snapshot| {
        if snapshot.generation() == 2 {
            return Err(());
        }
        save(store, snapshot)
    });
    let job = begin(&s, false).unwrap();
    let (_stop, close) = oneshot::channel();
    let mock = Mock::default();
    let calls = mock.clone();
    drive(
        s.clone(),
        job,
        close,
        move |shared, package, _, mut cancel, _, _| {
            let mock = mock.clone();
            async move {
                let report = mock.submit(shared.clone(), package).await;
                timeout(Duration::from_secs(10), async {
                    while shared.lock().unwrap().persistence.status() != Storage::Uncertain {
                        tokio::task::yield_now().await;
                    }
                })
                .await
                .unwrap();
                assert_eq!(shared.lock().unwrap().queue.active, Some(1));
                assert_eq!(cancel.try_recv(), Err(oneshot::error::TryRecvError::Empty));
                report
            }
        },
    )
    .await;
    assert_eq!(calls.count(), 1);
    assert_eq!(
        read(&root(&dir)).items()[0].attempt.as_ref().unwrap().phase,
        AttemptPhase::Intent
    );
    assert!(!shutdown(&s).await);
}

#[tokio::test]
async fn close_waits_for_intent_without_starting_a_transfer() {
    let (dir, s, gate) = gated(1, true);
    let mock = Mock::default();
    let task = mock.start(&s, false);
    gate.entered.await.unwrap();
    let closing = tokio::spawn({
        let s = s.clone();
        async move { shutdown(&s).await }
    });
    while !s.lock().unwrap().closing {
        tokio::task::yield_now().await;
    }
    gate.release.send(()).unwrap();
    assert!(closing.await.unwrap());
    task.await.unwrap();
    assert_eq!(mock.count(), 0);
    assert_eq!(read(&root(&dir)).items()[0].status, Status::Cancelled);
}

#[tokio::test]
async fn representative_checkpoint_cost() {
    for count in [1, 128, 2048] {
        let d = tempfile::tempdir().unwrap();
        let path = root(&d);
        let (mut p, mut q) = Persistence::start(&path);
        q.append((0..count).map(|i| package(d.path(), i)).collect())
            .unwrap();
        let mut copy_us = Vec::new();
        let mut durable_us = Vec::new();
        for i in 0..7 {
            if count > 1 {
                q.edit(Edit::Move {
                    id: 1,
                    target: count as u64,
                })
                .unwrap();
            }
            let t = Instant::now();
            let receipt = p.barrier(&q).unwrap();
            let copy = t.elapsed().as_micros();
            assert!(receipt.acknowledged().await);
            if i >= 2 {
                copy_us.push(copy);
                durable_us.push(t.elapsed().as_micros());
            }
        }
        let bytes = fs::metadata(path.join("queue.json")).unwrap().len();
        assert!(p.shutdown());
        println!("rows={count} bytes={bytes} enqueue_us={copy_us:?} total_us={durable_us:?}");
    }
}

#[tokio::test]
async fn automatic_advancement_stops_before_a_reviewed_retry() {
    let (_d, s) = fixture(true, save);
    s.lock().unwrap().retry_authorized.insert(2);
    let mock = Mock::default();
    mock.start(&s, false).await.unwrap();
    assert_eq!(mock.count(), 1);
    assert!(s.lock().unwrap().queue.paused);
    mock.start(&s, true).await.unwrap();
    assert_eq!(mock.count(), 2);
    assert!(shutdown(&s).await);
}

#[tokio::test]
async fn five_automatic_rows_commit_in_order_on_each_profile() {
    for profile in [
        nexus_engine::Profile::Classic,
        nexus_engine::Profile::Rawblue,
    ] {
        for diagnostics in [false, true] {
            let (d, s) = fixture(true, save);
            {
                let mut m = s.lock().unwrap();
                m.prefs.settings.profile = profile;
                m.queue
                    .append((3..=5).map(|i| package(d.path(), i)).collect())
                    .unwrap();
            }
            if diagnostics {
                enable_summary(&d, &s);
            }
            let mock = Mock::default();
            mock.start(&s, false).await.unwrap();
            assert_eq!(mock.count(), 5);
            let disk = read(&root(&d));
            assert_eq!(disk.generation(), 15);
            assert_eq!(disk.items().len(), 5);
            for (i, row) in disk.items().iter().enumerate() {
                assert_eq!(row.status, Status::ReportedComplete);
                let attempt = row.attempt.as_ref().unwrap();
                assert_eq!(attempt.destination.profile, profile);
                assert_eq!(attempt.number, 1);
                assert_eq!(attempt.task_id, Some(31 + i as u32));
            }
            assert!(shutdown(&s).await);
            if diagnostics {
                let log = summary(&d);
                assert_eq!(log.matches("desktop=next_intent").count(), 4);
                assert_eq!(log.matches("no_remaining_packages").count(), 1);
            }
        }
    }
}
