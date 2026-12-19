use super::*;
use crate::queue::{Edit, Queue, Status};
use crate::scan::{LIMIT, discover};
use std::fs;

fn samples() -> (TempDir, Vec<std::path::PathBuf>) {
    let (dir, pkg) = fixture(2048);
    drop(pkg);
    let first = dir.path().join("example.PKG");
    let paths = vec![
        first.clone(),
        dir.path().join("second.PkG"),
        dir.path().join("third.pkg"),
    ];
    for p in &paths[1..] {
        fs::copy(&first, p).unwrap();
    }
    (dir, paths)
}
fn prepared() -> (TempDir, Queue) {
    let (dir, paths) = samples();
    let mut q = Queue::default();
    let d = discover(paths, false, |_| false);
    assert_eq!(q.append(d.direct).unwrap(), 3);
    (dir, q)
}

#[test]
fn multifile_append_dedup_order_and_removal() {
    let (_dir, paths) = samples();
    let mut q = Queue::default();
    let mut input = paths[..2].to_vec();
    input.push(input[0].clone());
    let d = discover(input, false, |_| false);
    assert_eq!(d.counts.duplicates, 1);
    assert_eq!(q.append(d.direct).unwrap(), 2);
    let rev = q.revision;
    assert_eq!(
        q.append(discover(paths, false, |_| false).direct).unwrap(),
        1
    );
    assert!(matches!(q.begin(rev, false), Err(Fault::NoPackage)));
    q.edit(Edit::Move { id: 3, target: 1 }).unwrap();
    assert_eq!(q.rows().iter().map(|r| r.id).collect::<Vec<_>>(), [3, 1, 2]);
    q.edit(Edit::Remove(vec![3, 2])).unwrap();
    assert_eq!(q.rows()[0].id, 1);
    q.edit(Edit::Clear).unwrap();
    assert!(q.rows().is_empty());
}

#[test]
fn active_item_protected_and_stop_after_current_releases_queue() {
    let (_dir, mut q) = prepared();
    q.begin(q.revision, false).unwrap();
    assert!(q.begin(q.revision, false).is_err());
    for edit in [
        Edit::Remove(vec![1, 2]),
        Edit::Move { id: 1, target: 2 },
        Edit::Move { id: 2, target: 1 },
        Edit::Clear,
        Edit::Retry(1),
        Edit::Skip(1),
    ] {
        assert_eq!(q.edit(edit), Err(Fault::Busy));
    }
    q.edit(Edit::Move { id: 3, target: 2 }).unwrap();
    q.stop_after();
    assert!(q.stopping);
    q.update(Report {
        stage: Stage::ReportedComplete,
        ..Report::default()
    });
    assert!(!q.paused && q.active.is_none());
    q.edit(Edit::ClearCompleted).unwrap();
    assert_eq!(q.rows().len(), 2);
    assert_eq!(q.rows()[0].id, 3);
}

#[tokio::test]
async fn sequential_transfers_require_confirmation_and_submit_exactly_once() {
    let (_dir, mut q) = prepared();
    let (receiver, state) = mock().await;
    let mut receiver = Some(receiver);
    let mut previous = String::new();
    for i in 0..2 {
        if i == 1 {
            assert!(q.paused);
            assert!(q.begin(q.revision, false).is_err());
            assert!(client().get(&previous).send().await.is_err());
        }
        let file = q.begin(q.revision, i == 1).unwrap();
        let r = receiver.take().unwrap();
        let remote = r.remote;
        let (_tx, rx) = oneshot::channel();
        run(r, file.reopen().unwrap(), rx, |report| q.update(report)).await;
        assert_eq!(q.rows()[i].status, Status::ReportedComplete);
        assert_eq!(q.rows()[i].percent, 100.);
        assert_eq!(q.rows()[i + 1].status, Status::Pending);
        let m = state.lock().unwrap();
        assert_ne!(previous, m.url);
        previous = m.url.clone();
        assert_eq!(m.calls.iter().filter(|s| *s == "install").count(), i + 1);
        receiver =
            Some(Receiver::build(HOST, remote, Profile::Rawblue, Duration::from_secs(2)).unwrap());
    }
}

#[tokio::test]
async fn lost_submission_blocks_start_until_operator_decides() {
    let (_dir, mut q) = prepared();
    let (r, m) = mock().await;
    m.lock().unwrap().lost_reply = true;
    let file = q.begin(q.revision, false).unwrap();
    let (_tx, rx) = oneshot::channel();
    run(r, file.reopen().unwrap(), rx, |report| q.update(report)).await;
    assert_eq!(q.rows()[0].status, Status::Uncertain);
    assert!(q.begin(q.revision, false).is_err() && q.begin(q.revision, true).is_err());
    q.edit(Edit::Skip(1)).unwrap();
    assert_eq!(q.rows()[0].status, Status::Skipped);
    assert_eq!(q.rows()[1].status, Status::Pending);
    assert_eq!(m.lock().unwrap().calls, ["is_exists", "install"]);
}

#[tokio::test]
async fn rejection_stops_queue_and_retry_needs_explicit_start() {
    let (_dir, mut q) = prepared();
    let r = probe_server(
        Router::new()
            .route(
                "/api/is_exists",
                post(|| async { Json(json!({"status":"success","exists":false})) }),
            )
            .route(
                "/api/install",
                post(|| async { Json(json!({"status":"fail","error_code":"0x80990015"})) }),
            ),
        Profile::Classic,
    )
    .await;
    let file = q.begin(q.revision, false).unwrap();
    let (_tx, rx) = oneshot::channel();
    run(r, file.reopen().unwrap(), rx, |report| q.update(report)).await;
    assert_eq!(q.rows()[0].status, Status::Failed);
    assert!(q.begin(q.revision, false).is_err());
    q.edit(Edit::Retry(1)).unwrap();
    assert_eq!(q.rows()[0].status, Status::Pending);
    assert!(q.active.is_none());
}

#[tokio::test]
async fn cancellation_does_not_start_next_item() {
    let (_dir, mut q) = prepared();
    let (r, m) = mock().await;
    let file = q.begin(q.revision, false).unwrap();
    let (tx, rx) = oneshot::channel();
    let mut stop = Some(tx);
    run(r, file.reopen().unwrap(), rx, |report| {
        if report.stage == Stage::Waiting {
            stop.take().unwrap().send(()).unwrap();
        }
        q.update(report);
    })
    .await;
    assert_eq!(q.rows()[0].status, Status::Cancelled);
    assert!(q.begin(q.revision, false).is_err());
    assert_eq!(q.rows()[1].status, Status::Pending);
    assert!(m.lock().unwrap().stop);
}

#[test]
fn recursive_scan_handles_missing_folders_mixed_case_and_malformed_files() {
    let (dir, paths) = samples();
    let sub = dir.path().join("nested");
    fs::create_dir(&sub).unwrap();
    fs::copy(&paths[0], sub.join("inner.Pkg")).unwrap();
    fs::write(sub.join("bad.pkg"), "invalid").unwrap();
    fs::write(sub.join("ignore.txt"), "ignore").unwrap();
    let roots = vec![dir.path().join("missing"), dir.path().to_owned()];
    let shallow = discover(roots.clone(), false, |_| false);
    assert_eq!(shallow.results.len(), 3);
    assert_eq!(shallow.counts.skipped, 1);
    let deep = discover(roots, true, |_| false);
    assert_eq!(deep.results.len(), 5);
    assert_eq!(deep.counts.skipped, 2);
    assert_eq!(
        deep.results
            .iter()
            .filter(|r| r.fault == Some(Fault::Header))
            .count(),
        1
    );
}

#[test]
fn scan_cancellation_and_input_bound() {
    let (dir, paths) = samples();
    let d = discover(vec![dir.path().to_owned()], true, |c| c.found >= 1);
    assert!(d.counts.cancelled);
    assert_eq!(d.results.len(), 1);
    let d = discover(vec![paths[0].clone(); LIMIT + 1], true, |_| false);
    assert!(d.counts.limited);
    assert_eq!(d.counts.visited, LIMIT);
    assert_eq!(d.direct.len(), 1);
}

#[test]
fn stale_references_reject_changed_deleted_and_replaced_files() {
    let (_dir, paths) = samples();
    let d = discover(paths.clone(), false, |_| false);
    let mut data = fs::read(&paths[0]).unwrap();
    data[0x100] = 1;
    fs::write(&paths[0], data).unwrap();
    fs::remove_file(&paths[1]).unwrap();
    fs::rename(&paths[2], paths[2].with_extension("old")).unwrap();
    fs::copy(paths[2].with_extension("old"), &paths[2]).unwrap();
    assert!(matches!(d.direct[0].reopen(), Err(Fault::Changed)));
    assert!(matches!(d.direct[1].reopen(), Err(Fault::FileAccess)));
    assert!(matches!(d.direct[2].reopen(), Err(Fault::Changed)));
}

#[test]
fn sparse_large_reference_reopens_without_whole_file_read() {
    let size = 5u64 << 30;
    let (dir, pkg) = fixture(size);
    drop(pkg);
    let d = discover(vec![dir.path().to_owned()], false, |_| false);
    let f = d.results[0].file.as_ref().unwrap();
    assert_eq!(f.reopen().unwrap().read(size - 4, 4).unwrap(), b"tail");
}

#[test]
fn link_loop_and_explicit_link_roots_are_not_followed() {
    let (dir, _) = samples();
    let link = dir.path().join("back");
    #[cfg(windows)]
    {
        let output=std::process::Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command","New-Item -ItemType Junction -Path $env:NEXUS_TEST_LINK -Target $env:NEXUS_TEST_ROOT -ErrorAction Stop | Out-Null"]).env("NEXUS_TEST_LINK",&link).env("NEXUS_TEST_ROOT",dir.path()).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    #[cfg(windows)]
    {
        let file_link = dir.path().join("linked.pkg");
        match std::os::windows::fs::symlink_file(dir.path().join("example.PKG"), &file_link) {
            Ok(()) => {
                assert!(PackageRef::inspect(&file_link).is_err());
                let scanned = discover(vec![dir.path().to_owned()], true, |_| false);
                assert_eq!(scanned.results.len(), 3);
                assert_eq!(scanned.counts.skipped, 2);
                fs::remove_file(file_link).unwrap();
                println!("File symlink and directory junction exercised");
            }
            Err(e) if e.raw_os_error() == Some(1314) => {
                println!("Windows symlink privilege unavailable. Junction test still runs.")
            }
            Err(e) => panic!("symlink fixture failed: {e}"),
        }
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path(), &link).unwrap();
    let d = discover(vec![dir.path().to_owned(), link.clone()], true, |_| false);
    assert_eq!(d.counts.skipped, 2);
    assert_eq!(d.results.len(), 3);
    assert!(PackageRef::inspect(&link.join("example.PKG")).is_err());
}

#[cfg(windows)]
#[test]
fn lexical_path_safety_and_normalization() {
    for path in [
        r"C:\x\..\a.pkg",
        r"C:\con.pkg",
        r"\\host\pipe\test",
        r"\\host\x:bad\path",
        r"\\?\GLOBALROOT\sample",
        r"\\host@SSL\share\test",
        r"C:\dir:stream\x.pkg",
    ] {
        assert!(check_path(std::path::Path::new(path)).is_err());
    }
    use crate::package::path_key;
    assert_eq!(
        path_key(std::path::Path::new(r"\\?\UNC\host\Share\file.PKG")),
        path_key(std::path::Path::new(r"\\HOST\share\FILE.pkg"))
    );
}

#[tokio::test]
async fn drain_allows_late_query_then_revokes_listener() {
    let (_dir, pkg) = fixture(2048);
    let mut s = Server::start(HOST, HOST, pkg).await.unwrap();
    let url = s.url.clone();
    let task = tokio::spawn(async move { s.drain().await });
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(
        client()
            .get(format!("{url}?late"))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    task.await.unwrap().unwrap();
    assert!(client().get(url).send().await.is_err());
}

#[tokio::test]
async fn stalled_inflight_request_cannot_keep_listener_alive() {
    let (_dir, pkg) = fixture(2048);
    let mut s = Server::start(HOST, HOST, pkg).await.unwrap();
    let mut socket = TcpStream::connect(
        s.url
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap(),
    )
    .await
    .unwrap();
    socket.write_all(b"GET /").await.unwrap();
    assert_eq!(
        timeout(Duration::from_secs(7), s.drain()).await.unwrap(),
        Err(Fault::DrainTimeout)
    );
    drop(s);
}

#[cfg(windows)]
#[test]
fn inaccessible_directory_does_not_hide_accessible_siblings() {
    use std::os::windows::fs::OpenOptionsExt;
    let (dir, paths) = samples();
    let locked = dir.path().join("locked");
    fs::create_dir(&locked).unwrap();
    fs::copy(&paths[0], locked.join("inside.pkg")).unwrap();
    let _guard = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .custom_flags(0x02000000)
        .open(&locked)
        .unwrap();
    let out = discover(vec![dir.path().to_owned()], true, |_| false);
    assert_eq!(out.counts.skipped, 1);
    assert_eq!(out.results.len(), 3);
}

#[test]
fn hundreds_of_packages_keep_only_lightweight_references() {
    let (dir, paths) = samples();
    for n in 0..300 {
        fs::hard_link(&paths[0], dir.path().join(format!("item-{n}.pkg"))).unwrap();
    }
    let mut out = discover(vec![dir.path().to_owned()], true, |_| false);
    let mut q = Queue::default();
    assert_eq!(
        q.append(out.results.drain(..).filter_map(|r| r.file).collect())
            .unwrap(),
        303
    );
    fs::write(&paths[0], "replaced").unwrap();
    assert!(matches!(
        q.begin(q.revision, false).unwrap().reopen(),
        Err(Fault::Header)
    ));
}
#[test]
fn weighted_summary_and_final_rate_inputs() {
    let (dir, paths) = samples();
    let mut larger = header(6144).to_vec();
    larger.resize(6144, 0);
    fs::write(&paths[1], larger).unwrap();
    let mut q = Queue::default();
    q.append(discover(paths[..2].to_vec(), false, |_| false).direct)
        .unwrap();
    q.begin(q.revision, false).unwrap();
    q.update(Report {
        stage: Stage::ReportedComplete,
        elapsed_ms: 2000,
        ..Report::default()
    });
    assert_eq!(q.summary().percent, 25.);
    q.begin(q.revision, true).unwrap();
    q.update(Report {
        stage: Stage::Tracking,
        progress: Some(rpi::Progress::parse(&json!({"progress_percent":50})).unwrap()),
        ..Report::default()
    });
    let stats = q.summary();
    assert_eq!(
        (stats.completed, stats.total, stats.finished_ms),
        (1, 2, 2000)
    );
    assert_eq!(
        (stats.remaining, stats.percent, stats.finished_bytes),
        (3072., 62.5, 2048.)
    );
    drop(dir);
}

async fn automatic_mock(second: Value) -> (Receiver, Arc<Mutex<Vec<String>>>) {
    scripted_mock(Profile::Classic, vec![full(), second]).await
}
async fn scripted_mock(
    profile: Profile,
    replies: Vec<Value>,
) -> (Receiver, Arc<Mutex<Vec<String>>>) {
    sized_mock(profile, replies, 2048).await
}
pub(super) async fn sized_mock(
    profile: Profile,
    replies: Vec<Value>,
    size: usize,
) -> (Receiver, Arc<Mutex<Vec<String>>>) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let log = calls.clone();
    let polls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let app = Router::new()
        .route(
            "/api/is_exists",
            post(|| async { Json(json!({"status":"success","exists":false})) }),
        )
        .route(
            "/api/install",
            post(move |Json(body): Json<Value>| {
                let log = log.clone();
                async move {
                    let url = body["packages"][0].as_str().unwrap().to_owned();
                    log.lock().unwrap().push(url.clone());
                    let chunk = client()
                        .get(format!("{url}?q=1"))
                        .send()
                        .await
                        .unwrap()
                        .bytes()
                        .await
                        .unwrap();
                    assert_eq!(chunk.len(), size);
                    Json(json!({"status":"success","task_id":1}))
                }
            }),
        )
        .route(
            "/api/get_task_progress",
            post(move || {
                let i = polls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let response = replies[i.min(replies.len() - 1)].clone();
                async move { Json(response) }
            }),
        )
        .route(
            "/api/stop_task",
            post(|| async { Json(json!({"status":"success"})) }),
        );
    (probe_server(app, profile).await.with_automatic(true), calls)
}
fn full() -> Value {
    json!({"status":"success","transferred_total":2048,"length_total":2048,"error":0})
}

#[tokio::test]
async fn automatic_two_verified_transfers_same_receiver_once_each() {
    let (_dir, mut q) = prepared();
    q.edit(Edit::Remove(vec![3])).unwrap();
    let (r, calls) = automatic_mock(full()).await;
    let dest = r.remote;
    let mut next = Some(r);
    let mut confirm = false;
    while let Some(receiver) = next.take() {
        let file = q.begin(q.revision, confirm).unwrap();
        let (_tx, rx) = oneshot::channel();
        let mut last = Report::default();
        run(receiver, file.reopen().unwrap(), rx, |r| {
            last = r;
            q.update(r)
        })
        .await;
        assert!(last.advance);
        if q.can_advance(last) {
            confirm = true;
            next = Some(
                Receiver::build(HOST, dest, Profile::Classic, Duration::from_secs(2))
                    .unwrap()
                    .with_automatic(true),
            );
        }
    }
    assert_eq!(q.summary().completed, 2);
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert_ne!(calls[0], calls[1]);
}

async fn verify_second(second: Value, stop: bool, cancel: bool) -> (Queue, Report) {
    let (_dir, mut q) = prepared();
    let (r, calls) = automatic_mock(second).await;
    let file = q.begin(q.revision, false).unwrap();
    let (tx, rx) = oneshot::channel();
    let mut sender = Some(tx);
    let mut last = Report::default();
    run(r, file.reopen().unwrap(), rx, |r| {
        if r.stage == Stage::Draining {
            if stop {
                q.stop_after();
            }
            if cancel {
                sender.take().unwrap().send(()).unwrap();
            }
        }
        last = r;
        q.update(r);
    })
    .await;
    assert_eq!(calls.lock().unwrap().len(), 1);
    assert!(!q.can_advance(last));
    (q, last)
}
#[tokio::test]
async fn percentage_only_requires_manual_review() {
    let (q, r) = verify_second(
        json!({"status":"success","progress_percent":100}),
        false,
        false,
    )
    .await;
    assert!(q.paused && !r.advance);
}
#[tokio::test]
async fn missing_completion_reply_is_uncertain() {
    let (q, _) = verify_second(json!({}), false, false).await;
    assert_eq!(q.rows()[0].status, Status::Uncertain);
}
#[tokio::test]
async fn late_console_error_stops_automatic_queue() {
    let (q, r) = verify_second(
        json!({"status":"success","error":"0x80991404"}),
        false,
        false,
    )
    .await;
    assert!(matches!(r.fault, Some(Fault::ConsoleError(_))));
    assert_eq!(q.rows()[0].status, Status::Failed);
}
#[tokio::test]
async fn cancel_during_completion_blocks_automatic_next() {
    let (q, _) = verify_second(full(), false, true).await;
    assert_eq!(q.rows()[0].status, Status::Cancelled);
}
#[tokio::test]
async fn stop_after_current_beats_automatic_advance() {
    let (q, r) = verify_second(full(), true, false).await;
    assert!(r.advance && !q.paused && q.active.is_none());
}
fn startup() -> Value {
    json!({"status":"success","error":0,"bits":522,"length_total":0,"transferred_total":0,
 "length":0,"transferred":0,"rest_sec_total":4294967295u64,"rest_sec":4294967295u64})
}

async fn startup_session(
    profile: Profile,
    replies: Vec<Value>,
    cancel_at: Option<Stage>,
) -> (Queue, Vec<Report>, String) {
    let (_dir, mut q) = prepared();
    let file = q.begin(q.revision, false).unwrap();
    let (receiver, calls) = scripted_mock(profile, replies).await;
    let lines = Arc::new(Mutex::new(Vec::new()));
    let log = lines.clone();
    let receiver = receiver.with_diagnostics(move |line| log.lock().unwrap().push(line));
    let (tx, rx) = oneshot::channel();
    let mut sender = Some(tx);
    let mut reports = Vec::new();
    timeout(
        Duration::from_secs(20),
        run(receiver, file.reopen().unwrap(), rx, |r| {
            if Some(r.stage) == cancel_at
                && let Some(tx) = sender.take()
            {
                tx.send(()).unwrap();
            }
            q.update(r);
            reports.push(r);
        }),
    )
    .await
    .unwrap();
    assert_eq!(calls.lock().unwrap().len(), 1);
    let trace = lines.lock().unwrap().join("\n");
    (q, reports, trace)
}

#[tokio::test]
async fn classic_initialization_recovers_and_allows_verified_advance() {
    tokio::join!(
        initialization_for(Profile::Classic),
        initialization_for(Profile::Rawblue)
    );
}
async fn initialization_for(profile: Profile) {
    let mut first = startup();
    first["bits"] = json!(0);
    let partial = json!({"status":"success","error":0,"length_total":2048,"transferred_total":512});
    let (q, events, trace) =
        startup_session(profile, vec![first, partial, full(), full()], None).await;
    assert!(events.iter().any(|r| r.stage == Stage::Initializing
        && r.progress.is_none()
        && r.fault.is_none()
        && !r.advance));
    assert!(
        events
            .iter()
            .any(|r| r.stage == Stage::Tracking && r.progress.unwrap().percent == 25.)
    );
    assert!(!events.iter().any(|r| r.stage == Stage::Reconnecting));
    assert!(q.can_advance(*events.last().unwrap()));
    assert!(trace.contains("result=Initializing") && trace.contains("rest_sec_total=4294967295"));
    assert_eq!(trace.matches("op=get_task_progress ").count(), 4);
}

#[tokio::test]
async fn classic_immediate_completion_still_requires_a_second_exact_report() {
    let (q, events, trace) =
        startup_session(Profile::Classic, vec![startup(), full(), full()], None).await;
    assert!(q.can_advance(*events.last().unwrap()));
    assert_eq!(trace.matches("op=get_task_progress ").count(), 3);
    assert!(
        events
            .iter()
            .any(|r| r.stage == Stage::Draining && !r.advance)
    );
}
#[tokio::test]
async fn startup_shape_during_verification_is_uncertain() {
    let (q, events, _) =
        startup_session(Profile::Classic, vec![startup(), full(), startup()], None).await;
    let last = *events.last().unwrap();
    assert_eq!(last.fault, Some(Fault::ProgressUnavailable));
    assert!(!q.can_advance(last));
    assert_eq!(q.rows()[0].status, Status::Uncertain);
}
#[tokio::test]
async fn repeated_initialization_then_progress_allows_automatic_advance() {
    async fn check(profile: Profile) {
        // The Classic capture had two identical placeholders before the first
        // positive byte count. Scale the package to the loopback fixture.
        let partial =
            json!({"status":"success","error":0,"length_total":2048,"transferred_total":44});
        let (q, events, trace) = startup_session(
            profile,
            vec![startup(), startup(), partial, full(), full()],
            None,
        )
        .await;
        assert_eq!(trace.matches("result=Initializing").count(), 2, "{trace}");
        assert_eq!(trace.matches("op=get_task_progress ").count(), 5);
        assert!(
            events
                .iter()
                .all(|r| r.fault.is_none() && r.stage != Stage::Reconnecting)
        );
        assert!(
            events
                .iter()
                .any(|r| r.stage == Stage::Tracking && r.progress.unwrap().received == Some(44))
        );
        let last = *events.last().unwrap();
        assert_eq!(last.stage, Stage::ReportedComplete);
        assert!(q.can_advance(last), "{trace}");
    }
    tokio::join!(check(Profile::Classic), check(Profile::Rawblue));
}

#[tokio::test]
async fn initialization_after_tracking_remains_a_protocol_reset() {
    async fn check(profile: Profile) {
        let partial =
            json!({"status":"success","error":0,"length_total":2048,"transferred_total":512});
        let (q, events, trace) =
            startup_session(profile, vec![partial, startup(), full(), full()], None).await;
        assert!(!trace.contains("result=Initializing"));
        assert!(
            events
                .iter()
                .any(|r| r.stage == Stage::Reconnecting && r.fault == Some(Fault::Protocol))
        );
        let last = *events.last().unwrap();
        assert_eq!(last.stage, Stage::ReportedComplete);
        assert!(!last.advance && !q.can_advance(last));
    }
    tokio::join!(check(Profile::Classic), check(Profile::Rawblue));
}
#[tokio::test]
async fn cancel_during_initialization_stops_known_task() {
    let (q, events, trace) =
        startup_session(Profile::Classic, vec![startup()], Some(Stage::Initializing)).await;
    assert_eq!(events.last().unwrap().fault, Some(Fault::Cancelled));
    assert_eq!(trace.matches("op=stop_task ").count(), 1);
    assert_eq!(trace.matches("op=get_task_progress ").count(), 1);
    assert_eq!(q.rows()[0].status, Status::Cancelled);
}
#[tokio::test]
async fn rawblue_zero_percent_remains_progress_and_verifies_normally() {
    let mut first = startup();
    first["progress_percent"] = json!(0);
    first["total"] = json!(0);
    first["transferred_bytes"] = json!(0);
    let (q, events, _) = startup_session(Profile::Rawblue, vec![first, full(), full()], None).await;
    assert!(
        events
            .iter()
            .any(|r| r.stage == Stage::Tracking && r.progress.unwrap().percent == 0.)
    );
    assert!(
        !events
            .iter()
            .any(|r| matches!(r.stage, Stage::Initializing | Stage::Reconnecting))
    );
    assert!(q.can_advance(*events.last().unwrap()));
}
#[tokio::test]
async fn initialization_never_masks_task_faults_or_malformed_statistics() {
    for profile in [Profile::Classic, Profile::Rawblue] {
        for (field, value, fault) in [
            (
                "error_code",
                json!("0x80991404"),
                Fault::ConsoleError(RpiCode(0x80991404)),
            ),
            ("error", json!("bad"), Fault::Protocol),
            ("rest_sec", json!(0), Fault::Protocol),
            ("transferred", json!(1), Fault::Protocol),
            ("progress_percent", json!(100), Fault::Protocol),
            ("length_total", Value::Null, Fault::Protocol),
        ] {
            let mut data = startup();
            data[field] = value;
            let api = Router::new().route(
                "/api/get_task_progress",
                post(move || async move { Json(data) }),
            );
            let receiver = probe_server(api, profile).await;
            assert_eq!(receiver.progress(1, true).await.unwrap_err(), fault);
        }
    }
}
