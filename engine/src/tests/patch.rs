use super::*;
use crate::{evidence::Connection, rpi::Progress};
use std::sync::atomic::{AtomicU64, Ordering};

const A: (u64, u64) = (7_143_424, 3_145_728);
const B: (u64, u64) = (6_390_087_680, 3_670_016);
const LATEST: [u32; 3] = [1_161_245_194, 1_161_245_198, 1_161_245_198];

pub(super) fn patch((size, offset): (u64, u64), flags: u32) -> (TempDir, Package) {
    let (dir, p) = fixture(size);
    drop(p);
    let mut h = header(size);
    for (pos, n) in [
        (0x20, 8192),
        (0x28, offset - 8192),
        (0x410, offset),
        (0x418, size - offset),
        (0x428, size),
    ] {
        h[pos..pos + 8].copy_from_slice(&n.to_be_bytes());
    }
    for (pos, n) in [
        (0x74, 0x1a),
        (0x78, flags),
        (0x7c, offset as u32),
        (0x404, 1),
    ] {
        h[pos..pos + 4].copy_from_slice(&n.to_be_bytes());
    }
    let path = dir.path().join("example.PKG");
    File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .write_all(&h)
        .unwrap();
    (dir, Package::open(&path).unwrap())
}

fn sample(n: u64, bits: u32) -> Value {
    json!({"status":"success","error":0,"bits":bits,"length":n,"length_total":n,"total":n,
        "transferred":n,"transferred_bytes":n,"transferred_total":n,
        "progress_percent":if n==0 {0}else{100},"num_index":1,"num_total":1,
        "preparing_percent":100,"local_copy_percent":100,"rest_sec":0,"rest_sec_total":0})
}

#[test]
fn patch_layout_is_checked_against_file_and_mount() {
    let (d, p) = patch(B, 0x62300000);
    assert_eq!(p.patch_offset(), Some(B.1));
    drop(p);
    let path = d.path().join("example.PKG");
    for position in [0x20, 0x28, 0x7c, 0x404, 0x410, 0x418, 0x420, 0x428] {
        let mut f = File::options().write(true).open(&path).unwrap();
        f.seek(SeekFrom::Start(position)).unwrap();
        f.write_all(&[255]).unwrap();
        drop(f);
        assert_eq!(Package::open(&path).unwrap().patch_offset(), None);
        let mut f = File::options().write(true).open(&path).unwrap();
        f.seek(SeekFrom::Start(position)).unwrap();
        f.write_all(&[0]).unwrap();
    }
    assert_eq!(patch(A, 0x0a000000).1.patch_offset(), None);
}

// Replay the production connection finalizer, without allocating multi-GiB bodies.
#[test]
fn both_physical_shapes_require_complete_independent_evidence() {
    for ((size, offset), [initial, terminal, bits], eligible) in [
        (A, [522, 526, 531], true),
        (B, [522, 526, 526], true),
        (A, LATEST, true),
        (B, [0x0723_020a, 0x7813_020e, 0x7813_020e], true),
        (A, [121, 765, 765], true),
        (A, [121, 121, 121], false),
    ] {
        let image = size - offset;
        for case in [
            "ok",
            "repeat",
            "gap",
            "no_prefix",
            "truncated",
            "wrong_total",
            "alias",
            "unknown_state",
            "unreliable",
            "regression",
            "late",
            "callback_error",
            "missing_tracking",
            "probe_masked_gap",
            "missing_promotion",
        ] {
            let mut e = Evidence::default();
            assert!(e.track_patch(size, offset));
            e.expect_task(7);
            let bytes = Arc::new(AtomicU64::new(0));
            e.bind(bytes.clone());
            let response = |start, end, n, ok| {
                let mut c = Connection::new(e.clone(), Arc::new(AtomicU64::new(n)));
                assert!(c.span.set(e.dispatch((start, end))).is_ok());
                e.response(
                    if start == 0 { 200 } else { 206 },
                    false,
                    Some((start, end)),
                );
                bytes.fetch_add(n, Ordering::Relaxed);
                c.success = ok;
            };
            if case != "missing_tracking" {
                e.poll(&sample(0, initial))
            }
            if case != "no_prefix" {
                response(0, size, 524288, false)
            }
            let preliminary = [12416, 13648].map(|start| {
                let c = Connection::new(e.clone(), Arc::new(AtomicU64::new(786432)));
                assert!(c.span.set(e.dispatch((start, size))).is_ok());
                bytes.fetch_add(786432, Ordering::Relaxed);
                c
            });
            if case != "missing_promotion" {
                response(65536, offset, offset - 65536, true);
            }
            let mid = offset + image / 2;
            response(offset, mid, mid - offset, true);
            response(offset, mid, mid - offset, true);
            match case {
                "repeat" | "late" => {}
                "probe_masked_gap" => response(0, size, size, true),
                "gap" => response(mid + 1, size, size - mid - 1, true),
                "truncated" => {
                    response(mid, size, 1024, false);
                    response(mid, size, size - mid, true)
                }
                _ => response(mid, size, size - mid, true),
            }
            drop(preliminary);
            if case == "unreliable" {
                e.lost()
            }
            if case == "callback_error" {
                e.response(416, false, None)
            }
            if case == "regression" {
                e.poll(&sample(100, 522));
                e.poll(&sample(0, 522))
            }
            let n = if case == "wrong_total" {
                image - 1
            } else {
                image
            };
            let first = sample(n, terminal);
            e.poll(&first);
            e.terminal(Progress::parse(&first).unwrap());
            let before = e.polls();
            let mut second = sample(n, if case == "unknown_state" { 403 } else { bits });
            if case == "alias" {
                second["total"] = json!(size)
            }
            e.poll(&second);
            e.confirmation(before, Some(Progress::parse(&second).unwrap()));
            if case == "late" {
                response(mid, size, size - mid, true)
            }
            assert_eq!(
                e.verified_complete(bytes.load(Ordering::Relaxed)),
                case == "ok" && eligible,
                "{case} {size} {bits}"
            );
            if case == "ok" && initial == LATEST[0] {
                let summary = e.summary(true, None);
                assert!(summary.contains("bits=1161245194"));
                assert!(summary.contains("bits=1161245198"));
            }
        }
    }
}

#[test]
fn preliminary_zero_length_observations_and_negative_controls() {
    fn progress_sample(
        transferred: u64,
        length: u64,
        percent: u64,
        bits: u32,
        rest_sec: u64,
    ) -> Value {
        // Logger omits num_index/num_total/preparing_percent/local_copy_percent.
        json!({
            "status": "success",
            "error": 0,
            "bits": bits,
            "length_total": length,
            "transferred_total": transferred,
            "total": length,
            "transferred_bytes": transferred,
            "length": length,
            "transferred": transferred,
            "progress_percent": percent,
            "rest_sec_total": rest_sec,
            "rest_sec": rest_sec,
            "num_index": 1,
            "num_total": 1,
            "preparing_percent": 100,
            "local_copy_percent": 100
        })
    }

    fn setup((size, offset): (u64, u64)) -> (Evidence, Arc<AtomicU64>) {
        let mut e = Evidence::default();
        assert!(e.track_patch(size, offset));
        e.expect_task(7);
        let bytes = Arc::new(AtomicU64::new(0));
        e.bind(bytes.clone());
        for (start, end) in [(0, offset), (offset, size)] {
            let n = end - start;
            let mut c = Connection::new(e.clone(), Arc::new(AtomicU64::new(n)));
            assert!(c.span.set(e.dispatch((start, end))).is_ok());
            e.response(206, false, Some((start, end)));
            bytes.fetch_add(n, Ordering::Relaxed);
            c.success = true;
        }
        (e, bytes)
    }

    // Both physical initialization observations followed by valid progress and
    // terminal sequences. Small update also tests an established image counter
    // strictly below the preliminary count (and zero) to prove no false regression.
    for ((size, offset), preliminary, established, [terminal_bits, confirm_bits]) in [
        (A, 3_080_192, Some(524_288), [LATEST[1], LATEST[1]]),
        (A, 3_080_192, Some(0), [526, 526]),
        (A, 3_080_192, None, [526, 531]),
        // Large update matches protocol.log (task_id=268435577) and auto-advance log.
        (B, 3_473_408, Some(34_275_328), [526, 526]),
    ] {
        let image = size - offset;
        let (e, bytes) = setup((size, offset));
        if (size, offset) == B {
            let first_zero = progress_sample(0, 0, 0, 522, u64::from(u32::MAX));
            e.poll(&first_zero);
            assert_eq!(Progress::parse(&first_zero).unwrap().percent, 0.0);
        }
        let init = progress_sample(preliminary, 0, 0, 522, u64::from(u32::MAX));
        let parsed_init = Progress::parse(&init).unwrap();
        assert_eq!(parsed_init.percent, 0.0);
        assert_eq!(parsed_init.total, None);
        assert_eq!(parsed_init.eta, None);
        e.poll(&init);
        let after_init = e.summary(true, None);
        assert!(after_init.contains("inconsistent=false"), "{after_init}");
        assert!(after_init.contains("regressions=0"), "{after_init}");
        assert!(after_init.contains("tracking=true"), "{after_init}");

        // Preliminary observation alone must never authorize completion.
        assert!(!e.verified_complete(bytes.load(Ordering::Relaxed)));

        if let Some(transferred) = established {
            let pct = transferred * 100 / image;
            let eta = if (size, offset) == B { 120 } else { 10 };
            let next = progress_sample(transferred, image, pct, 522, eta);
            e.poll(&next);
            let after_est = e.summary(true, None);
            assert!(after_est.contains("inconsistent=false"), "{after_est}");
            assert!(after_est.contains("regressions=0"), "{after_est}");
            assert!(!e.verified_complete(bytes.load(Ordering::Relaxed)));
        }

        let terminal = progress_sample(image, image, 100, terminal_bits, 0);
        e.poll(&terminal);
        e.terminal(Progress::parse(&terminal).unwrap());
        let before = e.polls();
        let confirm = progress_sample(image, image, 100, confirm_bits, 0);
        e.poll(&confirm);
        e.confirmation(before, Some(Progress::parse(&confirm).unwrap()));
        assert!(
            e.verified_complete(bytes.load(Ordering::Relaxed)),
            "{}",
            e.summary(true, None)
        );
    }

    // Preliminary observation explicitly fed to terminal/confirmation cannot complete.
    {
        let (e, bytes) = setup(A);
        let init = progress_sample(3_080_192, 0, 0, 522, u64::from(u32::MAX));
        let parsed = Progress::parse(&init).unwrap();
        e.poll(&init);
        e.terminal(parsed);
        let before = e.polls();
        e.poll(&init);
        e.confirmation(before, Some(parsed));
        assert!(!e.verified_complete(bytes.load(Ordering::Relaxed)));
    }

    // Negative controls covering malformed initialization, zero-length completion,
    // bounds, aliases, receiver errors, return-to-zero, and regressions.
    let (size, offset) = A;
    let image = size - offset;
    for case in [
        "exceeds_promotion_bound",
        "equals_image",
        "equals_size",
        "nonzero_progress_zero_length",
        "zero_length_completion",
        "zero_length_zero_transferred_completion",
        "alias_mismatch_transferred",
        "alias_mismatch_length",
        "alias_mismatch_total_size",
        "init_error",
        "init_missing_bits",
        "init_wrong_task",
        "return_to_zero_after_established",
        "return_to_zero_zero_after_established",
        "preliminary_regression",
        "established_regression",
        "received_gt_established_total",
        "missing_terminal_evidence",
    ] {
        let (e, bytes) = setup(A);
        let mut init = progress_sample(3_080_192, 0, 0, 522, u64::from(u32::MAX));
        match case {
            "exceeds_promotion_bound" => {
                init = progress_sample(offset + 1, 0, 0, 522, u64::from(u32::MAX))
            }
            "equals_image" => init = progress_sample(image, 0, 0, 522, u64::from(u32::MAX)),
            "equals_size" => init = progress_sample(size, 0, 0, 522, u64::from(u32::MAX)),
            "nonzero_progress_zero_length" => {
                init["progress_percent"] = json!(1);
            }
            "zero_length_completion" => {
                init["progress_percent"] = json!(100);
                assert!(Progress::parse(&init).is_err());
            }
            "zero_length_zero_transferred_completion" => {
                init = progress_sample(0, 0, 100, 522, 0);
                assert!(Progress::parse(&init).is_err());
            }
            "alias_mismatch_transferred" => {
                init["transferred_bytes"] = json!(3_080_193);
            }
            "alias_mismatch_length" => {
                init["total"] = json!(image);
            }
            "alias_mismatch_total_size" => {
                init["total_size"] = json!(1);
            }
            "init_error" => {
                init["error"] = json!(-8);
            }
            "init_missing_bits" => {
                init["bits"] = Value::Null;
            }
            "init_wrong_task" => {
                init["task_id"] = json!(99);
            }
            "return_to_zero_zero_after_established" => {
                init = progress_sample(0, 0, 0, 522, u64::from(u32::MAX));
            }
            _ => {}
        }
        e.poll(&init);
        match case {
            "return_to_zero_after_established" => {
                e.poll(&progress_sample(524_288, image, 13, 522, 10));
                e.poll(&progress_sample(3_080_192, 0, 0, 522, u64::from(u32::MAX)));
            }
            "return_to_zero_zero_after_established" => {
                e.poll(&progress_sample(524_288, image, 13, 522, 10));
                e.poll(&progress_sample(0, 0, 0, 522, u64::from(u32::MAX)));
            }
            "preliminary_regression" => {
                e.poll(&progress_sample(2_000_000, 0, 0, 522, u64::from(u32::MAX)));
            }
            "established_regression" => {
                e.poll(&progress_sample(524_288, image, 13, 522, 10));
                e.poll(&progress_sample(262_144, image, 6, 522, 10));
            }
            "received_gt_established_total" => {
                e.poll(&progress_sample(image + 1, image, 100, 522, 0));
            }
            _ => {}
        }
        if case != "missing_terminal_evidence" {
            let terminal = progress_sample(image, image, 100, 526, 0);
            e.poll(&terminal);
            e.terminal(Progress::parse(&terminal).unwrap());
            let before = e.polls();
            e.poll(&terminal);
            e.confirmation(before, Some(Progress::parse(&terminal).unwrap()));
        }
        assert!(
            !e.verified_complete(bytes.load(Ordering::Relaxed)),
            "{case}: {}",
            e.summary(true, None)
        );
    }
}

#[test]
fn complete_union_cannot_hide_an_intermediate_phase_or_conflicting_task() {
    let (size, offset) = A;
    let image = size - offset;
    for case in [
        "ok",
        "another_task",
        "malformed_id",
        "wrong_hex",
        "error",
        "missing_error",
        "preparing",
        "local_copy",
        "multiple_items",
        "eta",
        "missing_bits",
        "bad_initial",
        "returned_to_tracking",
        "more_data",
        "during_drain",
        "late_image",
    ] {
        let mut e = Evidence::default();
        assert!(e.track_patch(size, offset));
        e.expect_task(7);
        let bytes = Arc::new(AtomicU64::new(0));
        e.bind(bytes.clone());
        let send = |start, end| {
            let n = end - start;
            let mut c = Connection::new(e.clone(), Arc::new(AtomicU64::new(n)));
            assert!(c.span.set(e.dispatch((start, end))).is_ok());
            e.response(206, false, Some((start, end)));
            bytes.fetch_add(n, Ordering::Relaxed);
            c.success = true;
        };
        let mut progress = sample(0, LATEST[0]);
        if case == "bad_initial" {
            progress["transferred_bytes"] = json!(1);
        }
        e.poll(&progress);
        send(0, offset);
        if case != "late_image" {
            send(offset, size);
        }
        let mut first = sample(image, LATEST[1]);
        first["task_id"] = json!(7);
        let parsed = Progress::parse(&first).unwrap();
        e.poll(&first);
        e.terminal(parsed);
        let before = e.polls();
        let mut second = first;
        match case {
            "another_task" => second["task_id"] = json!(8),
            "malformed_id" => second["task_id"] = json!("bad"),
            "wrong_hex" => second["bits_hex"] = json!("020E"),
            "error" => second["error"] = json!(-8),
            "missing_error" => second["error"] = Value::Null,
            "preparing" => second["preparing_percent"] = json!(99),
            "local_copy" => second["local_copy_percent"] = json!(99),
            "multiple_items" => second["num_total"] = json!(2),
            "eta" => second["rest_sec_total"] = json!(1),
            "missing_bits" => second["bits"] = Value::Null,
            "returned_to_tracking" => second["bits"] = json!(LATEST[0]),
            "more_data" | "late_image" => send(offset, size),
            _ => {}
        }
        e.poll(&second);
        e.confirmation(before, Progress::parse(&second).ok());
        if case == "during_drain" {
            send(offset, size);
        }
        assert_eq!(
            e.verified_complete(bytes.load(Ordering::Relaxed)),
            case == "ok",
            "{case}"
        );
        if matches!(case, "more_data" | "during_drain" | "late_image") {
            assert!(e.summary(true, None).contains("post_terminal_activity"));
        }
    }
}

async fn session(diagnostics: bool, auto: bool, version: &'static str, error: bool) -> Report {
    let (_d, p) = patch(A, 0x62300000);
    let words: &'static [u32] = if error {
        &[522, 522, 526, 0]
    } else {
        &[522, 522, 526, 531]
    };
    execute(p, diagnostics, auto, version, words, false).await
}
async fn execute(
    p: Package,
    diagnostics: bool,
    auto: bool,
    version: &'static str,
    words: &'static [u32],
    repeat: bool,
) -> Report {
    let base = p.patch_offset().is_none();
    let size = p.metadata().size;
    let offset = p.patch_offset().unwrap_or(A.1);
    let listener = TcpListener::bind((HOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let polls = Arc::new(AtomicU64::new(0));
    let count = polls.clone();
    let status = get(move || async move {
        Json(
            json!({"status":"success","service":"PS4 Remote Package Installer",
            "author":"Ari","port":port,"version":version}),
        )
    });
    let installs = Arc::new(AtomicU64::new(0));
    let sent = installs.clone();
    let callback = Arc::new(std::sync::OnceLock::new());
    let installed = callback.clone();
    let install = post(move |Json(body): Json<Value>| {
        sent.fetch_add(1, Ordering::Relaxed);
        assert!(
            installed
                .set(body["packages"][0].as_str().unwrap().to_owned())
                .is_ok()
        );
        async move {
            let url = body["packages"][0].as_str().unwrap();
            for (start, end) in [(0, offset), (offset, size)] {
                let data = client()
                    .get(url)
                    .header("Range", format!("bytes={start}-{}", end - 1))
                    .send()
                    .await
                    .unwrap()
                    .bytes()
                    .await
                    .unwrap();
                assert_eq!(data.len() as u64, end - start);
            }
            Json(json!({"status":"success","task_id":1}))
        }
    });
    let progress = post(move |Json(body): Json<Value>| {
        assert_eq!(body["task_id"], 1);
        let i = count.fetch_add(1, Ordering::Relaxed);
        let callback = callback.clone();
        async move {
            if repeat && i == 2 {
                // Another clean image request while the first 100% is being
                // confirmed. Both unique and aggregate byte gates still pass.
                let data = client()
                    .get(callback.get().unwrap())
                    .header("Range", format!("bytes={offset}-"))
                    .send()
                    .await
                    .unwrap()
                    .bytes()
                    .await
                    .unwrap();
                assert_eq!(data.len() as u64, size - offset);
            }
            let bits = words[i as usize];
            Json(match i {
                0 => sample(0, bits),
                _ if bits == 0 => json!({"status":"success","error":-8}),
                _ if base => sample(size, bits),
                _ => sample(size - offset, bits),
            })
        }
    });
    let app = Router::new()
        .route(
            "/api/is_exists",
            post(|| async { Json(json!({"status":"success","exists":false})) }),
        )
        .route("/api/status", status)
        .route("/api/install", install)
        .route("/api/get_task_progress", progress);
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut r = Receiver::build(
        HOST,
        SocketAddrV4::new(HOST, port),
        Profile::Rawblue,
        Duration::from_secs(5),
    )
    .unwrap()
    .with_automatic(auto);
    let e = Evidence::new(size);
    if diagnostics {
        r = r.with_evidence(e.clone()).with_diagnostics(|_| {})
    }
    let (_tx, rx) = oneshot::channel();
    let mut report = Report::default();
    let mut terminal = None;
    run(r, p, rx, |p| {
        if p.stage == Stage::Draining {
            terminal = Some(std::time::Instant::now());
        }
        if p.advance {
            assert_eq!(p.stage, Stage::ReportedComplete);
            assert!(terminal.unwrap().elapsed() >= Duration::from_secs(4));
            assert_eq!(polls.load(Ordering::Relaxed), words.len() as u64);
        }
        report = p;
    })
    .await;
    assert_eq!(installs.load(Ordering::Relaxed), 1);
    assert_eq!(
        polls.load(Ordering::Relaxed),
        if !auto {
            2
        } else if base || version != "3.58" {
            3
        } else {
            words.len() as u64
        }
    );
    if diagnostics && report.advance && !base {
        assert!(e.summary(auto, Some(report)).contains("accepted=true"))
    }
    report
}

#[tokio::test]
async fn stuck_522_stays_manual() {
    let (_d, p) = patch(A, 0x62300000);
    let r = execute(p, true, true, "3.58", &[522; 5], false).await;
    assert_eq!(r.stage, Stage::ReportedComplete);
    assert!(!r.advance);
}

#[tokio::test]
async fn intermediate_activity_blocks_advance_even_with_two_matching_terminal_reports() {
    let (_d, p) = patch(A, 0x62300000);
    let r = execute(p, false, true, "3.58", &LATEST, true).await;
    assert_eq!(r.stage, Stage::ReportedComplete);
    assert_eq!(r.served, A.0 + (A.0 - A.1));
    assert!(!r.advance);
}

#[tokio::test]
async fn varying_words_require_a_stable_pair_and_work_without_logging() {
    let (_d, p) = patch(A, 0x62300000);
    let r = execute(
        p,
        false,
        true,
        "3.58",
        &[0x2040_020a, 0x1140_020e, 0x2140_020e, 0x2140_020e],
        false,
    )
    .await;
    assert!(r.advance);
}

#[tokio::test]
async fn five_rows_two_transitional_updates() {
    five_rows(&[522, 522, 526, 526], &[522, 522, 526, 531]).await;
}

#[tokio::test]
async fn five_rows_with_physical_receiver_sequences() {
    five_rows(&LATEST, &[522, 526, 526]).await;
}

async fn five_rows(update_a: &'static [u32], update_b: &'static [u32]) {
    let mut q = crate::queue::Queue::default();
    let mut dirs = Vec::new();
    for i in 0..5 {
        let (d, p) = if i % 2 == 1 {
            patch((A.0, if i == 1 { A.1 } else { B.1 }), 0x62300000)
        } else {
            fixture(A.0)
        };
        drop(p);
        q.append(vec![
            PackageRef::inspect(&d.path().join("example.PKG")).unwrap(),
        ])
        .unwrap();
        dirs.push(d);
    }
    for i in 0..5 {
        let p = q.begin(q.revision, i != 0).unwrap().reopen().unwrap();
        let words: &'static [u32] = match i {
            1 => update_a,
            3 => update_b,
            _ => &[394, 398, 403],
        };
        let r = execute(p, i < 2, true, "3.58", words, false).await;
        q.update(r);
        assert_eq!(q.can_advance(r), i < 4);
    }
    assert_eq!(q.summary().completed, 5);
}

#[tokio::test]
async fn verified_update_with_and_without_diagnostics() {
    let (on, off) = tokio::join!(
        session(true, true, "3.58", false),
        session(false, true, "3.58", false)
    );
    for report in [on, off] {
        assert!(report.advance, "{report:?}");
        assert_eq!(report.stage, Stage::ReportedComplete)
    }
}

#[tokio::test]
async fn manual_unknown_and_delayed_error_still_stop() {
    let (manual, unknown, late) = tokio::join!(
        session(false, false, "3.58", false),
        session(true, true, "3.59", false),
        session(false, true, "3.58", true)
    );
    assert!(!manual.advance && !unknown.advance && !late.advance);
    assert!(matches!(late.fault, Some(Fault::ConsoleError(_))));
}
