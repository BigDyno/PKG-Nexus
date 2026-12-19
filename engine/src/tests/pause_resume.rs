use super::*;
use axum::http::StatusCode;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tokio::sync::mpsc;

const TASK_ID: u64 = 42;
const SIZE: u64 = 2048;
const MIB: u64 = 1 << 20;

// Synthetic responses drive the real observation, dispatch and close paths
// without allocating multi-GiB bodies. The first capture starts after resume,
// so its interrupted span and additional confirmation are reconstructed.
#[test]
fn physical_rebases_require_acknowledgement_and_consistent_counts() {
    use crate::{evidence::Connection, rpi::Progress};
    for (size, offset, start, cut, buffered, word, first, last) in [
        (
            2_597_781_504u64,
            16_777_216u64,
            654_311_424u64,
            670_171_136u64,
            16_515_072u64,
            909325834,
            909325838,
            909325843,
        ),
        (
            6_390_087_680,
            3_670_016,
            2_671_247_360,
            2_677_211_136,
            6 * MIB,
            910506506,
            910506506,
            910506515,
        ),
    ] {
        for case in [
            "ok",
            "twice",
            "twice_shifted",
            "after_terminal",
            "candidate_above",
            "masked_gap",
            "short",
            "no_ack",
            "no_pause",
            "wrong_range",
            "wrong_total",
            "wrong_task",
            "regression",
            "premature",
            "progress_while_paused",
            "unexpected_disconnect",
            "early_move",
            "no_rebase",
            "changed_alias",
        ] {
            let image = size - offset;
            let mut e = Evidence::new(size);
            e.begin_transfer(size, offset);
            e.expect_task(TASK_ID);
            let bytes = Arc::new(AtomicU64::new(0));
            e.bind(bytes.clone());
            let response = |a, b, n, success| {
                let mut c = Connection::new(e.clone(), Arc::new(AtomicU64::new(n)));
                assert!(c.span.set((a, b)).is_ok());
                e.response(206, false, Some((a, b)));
                bytes.fetch_add(n, Ordering::Relaxed);
                c.success = success;
                c
            };
            let clean = |a, b| drop(response(a, b, b - a, true));
            let poll = |v: Value| {
                e.poll(&v);
                e.logical_progress(Progress::parse(&v).unwrap())
            };
            poll(progress_json(0, 0, word));
            drop(response(0, size, 786432, false));
            clean(65536, offset);
            let mut cursor = offset;
            let mut base = 0;
            let mut cuts = vec![(start, cut, buffered)];
            if case.starts_with("twice") {
                cuts.push((cut + 32 * MIB, cut + 36 * MIB, 5 * MIB));
            }
            for (a, checkpoint, produced) in cuts {
                if case == "masked_gap" {
                    clean(cursor, a - 1);
                    clean(cursor, a - 1);
                } else {
                    clean(cursor, a);
                }
                let at = checkpoint - offset;
                let n = at
                    - base
                    - if case == "twice_shifted" {
                        if base == 0 { 15731 } else { 196608 }
                    } else {
                        0
                    };
                let remaining = image - base;
                poll(progress_json(n - 1, remaining, word));
                let partial = response(
                    a,
                    a + 16 * MIB,
                    if case == "short" {
                        checkpoint - a - 1
                    } else {
                        produced
                    },
                    false,
                );

                drop(partial);
                let frozen = poll(progress_json(n, remaining, word + 32));
                if case != "no_pause" {
                    e.paused(frozen);
                }
                poll(progress_json(
                    n + u64::from(case == "progress_while_paused"),
                    remaining,
                    word + 30,
                ));
                e.resume_result(case != "no_ack");
                poll(progress_json(n, remaining, word));
                if case == "early_move" {
                    poll(progress_json(n + 1, remaining, word));
                }
                // Fresh metadata probes before the first resumed bulk GET.
                drop(response(172656, size, 786432, false));
                let probe = response(13312, size, 786432, false);
                cursor = checkpoint + 16 * MIB;
                let from = checkpoint + u64::from(case == "wrong_range");
                let next = response(from, cursor, cursor - from, true);
                let left = image - at;
                let mut raw = progress_json(
                    1572864,
                    left + u64::from(case == "wrong_total") - u64::from(case == "candidate_above"),
                    word,
                );
                if case == "wrong_task" {
                    raw["task_id"] = json!(43);
                }
                if case == "changed_alias" {
                    raw["transferred_bytes"] = json!(1);
                }
                if case == "no_rebase" {
                    raw = progress_json(n + 1572864, remaining, word);
                }
                let p = poll(raw);
                if matches!(case, "ok" | "twice" | "twice_shifted") {
                    assert_eq!(p.received, Some(at + 1572864));
                    assert_eq!(p.total, Some(image));
                }
                drop(next);
                if case == "regression" {
                    poll(progress_json(1, left, word));
                }
                if case == "premature" {
                    poll(progress_json(left, left, first));
                }
                if case == "unexpected_disconnect" {
                    drop(response(cursor, size, 1024, false));
                }
                drop(probe);
                base = at;
            }
            clean(cursor, size);
            let left = image - base;
            poll(progress_json(left, left, first));
            e.terminal();
            if case == "after_terminal" {
                clean(cursor, size);
            }
            let before = e.polls();
            let second = poll(progress_json(left, left, last));
            if matches!(case, "ok" | "twice" | "twice_shifted") {
                assert_eq!(second.received, Some(image));
            }
            e.confirmation(before, Some(second));
            let allowed = e.verified_complete();
            assert_eq!(
                allowed,
                matches!(
                    case,
                    "ok" | "twice"
                        | "twice_shifted"
                        | "after_terminal"
                        | "wrong_range"
                        | "premature"
                        | "unexpected_disconnect"
                ),
                "{case} {size} {}",
                e.summary(true, None)
            );
            let expected = match case {
                "wrong_total" => Some("invalid_remainder"),
                "wrong_task" => Some("task_identity_conflict"),
                "masked_gap" => Some("missing_unique_bytes"),
                _ => None,
            };
            if let Some(reason) = expected {
                let diag = e.summary(true, None);
                assert!(
                    diag.contains(&format!("first_veto={reason}")),
                    "{case} {diag}"
                );
            }
            if allowed {
                assert!(
                    e.summary(true, None)
                        .contains(if case.starts_with("twice") {
                            "resumes=2"
                        } else {
                            "resumes=1"
                        })
                );
            }
        }
    }
}

// File positions are absolute. Receiver counters are segment-relative.
#[test]
fn restart_coordinates_do_not_depend_on_timing_or_chunk_shape() {
    use crate::{evidence::Connection, rpi::Progress};
    let mut count = 0;
    for (size, offset) in [
        (24 * MIB, 0),
        (71 * MIB, 3 * MIB),
        (6_390_087_680, 3_670_016),
        (2_597_781_504, 16 * MIB),
    ] {
        let image = size - offset;
        for position in [
            image / 32,
            image / 2,
            image - image / 32,
            733_741_056,
            837_812_224,
        ] {
            if position >= image {
                continue;
            }
            for (delta, overlap) in [(0, 0), (15731, 655360), (196608, MIB), (131072, 786432)] {
                for (reset, receiver_first, echoes) in [
                    (false, true, 0),
                    (false, false, 2),
                    (true, true, 0),
                    (true, true, 3),
                    (true, false, 0),
                    (true, false, 2),
                    (true, false, 1),
                ] {
                    let task607 = offset == 16 * MIB
                        && position == 837_812_224
                        && delta == 131072
                        && reset
                        && !receiver_first
                        && echoes == 1;
                    let latest = offset == 16 * MIB
                        && position == 733_741_056
                        && delta == 196608
                        && reset
                        && !receiver_first
                        && echoes == 2;
                    let mut e = Evidence::new(size);
                    e.begin_transfer(size, offset);
                    e.expect_task(TASK_ID);
                    let bytes = Arc::new(AtomicU64::new(0));
                    e.bind(bytes.clone());
                    let get = |a, b, n, ok| {
                        let mut c = Connection::new(e.clone(), Arc::new(AtomicU64::new(n)));
                        assert!(c.span.set((a, b)).is_ok());
                        e.response(206, false, Some((a, b)));
                        bytes.fetch_add(n, Ordering::Relaxed);
                        c.success = ok;
                        c
                    };
                    let clean = |a, b| drop(get(a, b, b - a, true));
                    let poll = |n, length, bits| {
                        let mut v = progress_json(n, length, bits);
                        if receiver_first {
                            // Omit redundant fork-only fields.
                            v.as_object_mut().unwrap().remove("transferred_bytes");
                            v.as_object_mut().unwrap().remove("total");
                        }
                        e.poll(&v);
                        e.logical_progress(Progress::parse(&v).unwrap())
                    };
                    let cut = offset + position;
                    let frozen = position - delta;
                    let start = if task607 {
                        838_860_800
                    } else if latest {
                        738_197_504
                    } else {
                        cut - position.min(2 * MIB) / 2
                    };
                    let end = if task607 || latest {
                        start + 16 * MIB
                    } else {
                        size
                    };
                    let produced = (cut + overlap).min(end - 1);
                    if offset > 0 {
                        clean(0, offset);
                    }
                    clean(offset, start);
                    poll(frozen / 2, image, 522);
                    let partial = get(start, end, produced - start, false);
                    let delayed = receiver_first && echoes == 3;
                    let old = if delayed {
                        Some(partial)
                    } else {
                        drop(partial);
                        None
                    };
                    e.paused(poll(frozen, image, 552));
                    for _ in 0..echoes {
                        poll(frozen, image, 552);
                    }
                    e.resume_result(true);
                    for _ in 0..echoes {
                        poll(frozen, image, 522);
                    }
                    let left = size - cut;
                    let next = if task607 {
                        1_179_648
                    } else if latest {
                        50_069_504
                    } else {
                        left / 3
                    };
                    let segment = if reset { left } else { image };
                    let moved = || poll(if reset { next } else { position + next }, segment, 522);
                    if receiver_first {
                        moved();
                    }
                    drop(old);
                    let split = cut
                        + if latest || task607 {
                            16 * MIB
                        } else {
                            left / 4
                        };
                    let mut closing = None;
                    if task607 {
                        assert_eq!((cut, segment), (854_589_440, 1_743_192_064));
                        let body = get(cut, split, split - cut, true);
                        moved();
                        drop(body);
                        clean(split, size);
                    } else if latest {
                        clean(cut, split);
                        clean(split, split + 16 * MIB);
                        clean(split + 16 * MIB, split + 32 * MIB);
                        assert_eq!(segment, 1_847_263_232);
                    } else {
                        // Later range closes first, then the checkpoint range.
                        clean(split, size);
                        if echoes == 3 {
                            closing = Some(get(cut, split, split - cut, true));
                        } else {
                            clean(cut, split);
                        }
                    }
                    let p = moved();
                    assert_eq!((p.received, p.total), (Some(position + next), Some(image)));
                    if latest {
                        clean(split + 32 * MIB, size);
                    }
                    let terminal = if latest || task607 { 526 } else { 909325838 };
                    poll(segment, segment, terminal);
                    e.terminal();
                    drop(closing);
                    let before = e.polls();
                    let second = poll(
                        segment,
                        segment,
                        if receiver_first {
                            terminal + 1
                        } else {
                            terminal
                        },
                    );
                    e.confirmation(before, Some(second));
                    assert!(
                        e.verified_complete(),
                        "size={size} frozen={frozen} cut={cut} reset={reset} echoes={echoes} {}",
                        e.summary(true, None)
                    );
                    if latest {
                        let diag = e.summary(true, None);
                        for key in ["image_base=733741056", "resumes=1", "first_veto=none"] {
                            assert!(diag.contains(key), "{diag}");
                        }
                    }
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 448);
}

// Task 268435608. Replay the 228 HTTP responses without allocating the package.
// The two complete polls have different status words.
#[test]
fn base_setup_closing_after_paused_bulk_keeps_both_checkpoints() {
    use crate::{evidence::Connection, rpi::Progress};
    const FILE: u64 = 3_718_905_856;
    for case in ["capture", "late_bulk", "unsupported_probe"] {
        let mut e = Evidence::new(FILE);
        e.begin_transfer(FILE, 0);
        let bytes = Arc::new(AtomicU64::default());
        e.bind(bytes.clone());
        let get = |start, end, n, ok| {
            let mut c = Connection::new(e.clone(), Arc::new(AtomicU64::new(n)));
            assert!(c.span.set((start, end)).is_ok());
            e.response(
                if start == 0 { 200 } else { 206 },
                false,
                Some((start, end)),
            );
            bytes.fetch_add(n, Ordering::Relaxed);
            c.success = ok;
            c
        };
        let clean = |mut start: u64, end: u64| {
            while start < end {
                let next = (start + 16 * MIB).min(end);
                drop(get(start, next, next - start, true));
                start = next;
            }
        };
        let poll = |n, total, word| {
            let v = progress_json(n, total, word);
            e.poll(&v);
            e.logical_progress(Progress::parse(&v).unwrap())
        };
        drop(get(0, FILE, 786432, false));
        clean(10880, 11744);
        clean(242160, 244016);
        e.expect_task(268435608);
        poll(0, 0, 385);
        drop(get(0, FILE, 786432, false));
        let probe = || {
            get(
                12848,
                FILE,
                if case == "unsupported_probe" {
                    1_502_085_120 - 12848 + 1 // one byte beyond the verified prefix
                } else {
                    786432
                },
                false,
            )
        };
        let mut held = (case != "late_bulk").then(probe);
        poll(0, 0, 394);
        clean(65536, 8_912_896);
        if case == "late_bulk" {
            held = Some(probe());
        }
        let mut cursor = 8_912_896;
        for (start, produced, frozen) in [
            (1_502_085_120, 13_893_632, 1_515_192_320),
            (3_293_577_216, 16_777_216, 3_309_305_856),
        ] {
            clean(cursor, start);
            poll(start, FILE, 394);
            // 96 and 203. The latter produced its entire body without a clean close.
            let bulk = get(start, start + 16 * MIB, produced, false);
            drop(bulk);
            drop(held.take()); // 5 closes after 96, before the first frozen sample.
            e.paused(poll(frozen, FILE, 424));
            poll(frozen, FILE, 424);
            e.resume_result(true);
            poll(frozen, FILE, 394);
            poll(frozen, FILE, 394);
            cursor = frozen; // 97 and 204 start at these absolute file positions.
        }
        clean(cursor, FILE);
        poll(FILE, FILE, 394);
        e.terminal();
        let before = e.polls();
        let second = poll(FILE, FILE, 403);
        let gross = bytes.load(Ordering::Relaxed);
        if case == "capture" {
            assert_eq!(gross, 3_723_037_344);
        }
        e.confirmation(before, Some(second));
        let allowed = e.verified_complete();
        let diag = e.summary(true, None);
        assert!(allowed, "{case} {diag}");
        assert!(
            diag.contains("[2, 226, 0, 0, 0]") && diag.contains("resumes=2 rebases=0"),
            "{diag}"
        );
    }
}

// Replay task 610 with different connection close times and a split retry.
#[test]
fn full_retry_after_pause_610() {
    use crate::{evidence::Connection, rpi::Progress};
    const FILE: u64 = 2_702_901_248;
    const RETRY: u64 = 2_262_237_184;
    for mode in [
        "during",
        "late_close",
        "both_late",
        "split",
        "gap",
        "missing_ack",
    ] {
        let mut e = Evidence::new(FILE);
        e.begin_transfer(FILE, 0);
        let bytes = Arc::new(AtomicU64::default());
        e.bind(bytes.clone());
        let get = |a, b, n, ok| {
            let mut c = Connection::new(e.clone(), Arc::new(AtomicU64::new(n)));
            assert!(c.span.set((a, b)).is_ok());
            e.response(if a == 0 { 200 } else { 206 }, false, Some((a, b)));
            bytes.fetch_add(n, Ordering::Relaxed);
            c.success = ok;
            c
        };
        let clean = |mut a: u64, b: u64| {
            while a < b {
                let end = b.min(a + 16 * MIB);
                drop(get(a, end, end - a, true));
                a = end;
            }
        };
        let poll = |n, total, bits| {
            let v = progress_json(n, total, bits);
            e.poll(&v);
            e.logical_progress(Progress::parse(&v).unwrap())
        };
        drop(get(0, FILE, 524288, false));
        clean(10880, 11840);
        clean(180368, 182072);
        e.expect_task(268435610);
        poll(0, 0, 394);
        drop(get(0, FILE, 786432, false));
        let setup = get(13072, FILE, 786432, false);
        clean(65536, 15728640);
        poll(15728640, FILE, 394);
        clean(15728640, 1139802112);
        let mut first = Some(get(1139802112, 1156579328, 16252928, false));
        let resume = |floor, ack| {
            e.paused(poll(floor, FILE, 424));
            poll(floor, FILE, 424);
            e.resume_result(ack);
            poll(floor, FILE, 394);
        };
        if mode != "both_late" {
            drop(first.take());
        }
        drop(setup);
        resume(1154744320, true);
        clean(1154940928, RETRY);
        poll(2262106112, FILE, 394);

        let mut partial = Some(get(
            RETRY,
            RETRY + 16 * MIB,
            if mode == "gap" { 262143 } else { 786432 },
            false,
        ));

        if !matches!(mode, "late_close" | "both_late") {
            drop(partial.take());
        }
        resume(2262106112, mode != "missing_ack");
        if matches!(mode, "split" | "gap") {
            clean(RETRY + 262144, RETRY + 16 * MIB);
            clean(RETRY, RETRY + 262144 - u64::from(mode == "gap"));
            clean(RETRY + 16 * MIB, FILE);
        } else {
            clean(RETRY, FILE);
        }
        drop(partial);
        drop(first);
        poll(2661875712, FILE, 394);
        poll(FILE, FILE, 398);
        e.terminal();
        let before = e.polls();
        let last = poll(FILE, FILE, 403);

        e.confirmation(before, Some(last));
        let gross = bytes.load(Ordering::Relaxed);
        if mode == "during" {
            assert_eq!(gross, 2706836072);
        }
        let allowed = e.verified_complete();
        let diag = e.summary(true, None);
        assert_eq!(
            allowed,
            !matches!(mode, "gap" | "missing_ack"),
            "{mode} {diag}"
        );
        assert_eq!(diag.matches("first_veto=").count(), 1);
        assert!(!diag.contains("codes="));
        assert_eq!(diag.contains("unique=2702901248 missing=0"), mode != "gap");
        if allowed {
            assert!(diag.contains("resumes=2"));
        }
    }
}

#[derive(Default)]
struct MockState {
    installs: AtomicU64,
    pauses: AtomicU64,
    resumes: AtomicU64,
    stops: AtomicU64,
    polls: AtomicU64,
    paused: AtomicBool,
    received: AtomicU64,
    completed: AtomicBool,
    // Control response modes: "ok", "reject", "reject_code", "404", "405", "timeout"
    pause_mode: Mutex<&'static str>,
    resume_mode: Mutex<&'static str>,
    complete_on_pause_check: AtomicBool,
    disconnect_while_paused: AtomicBool,
    complete_on_resume_number: AtomicU64,
    url: std::sync::OnceLock<String>,
    rebase: bool,
    retained_extra: u64,
    open_body: Mutex<Option<reqwest::Response>>,
    resumed_polls: AtomicU64,
    base_confirmation: bool,
    update_offset: Option<u64>,
    successor_polls: AtomicU64,
}

fn progress_json(received: u64, size: u64, bits: u32) -> Value {
    let pct = (received * 100).checked_div(size).unwrap_or(0).min(100);
    json!({
        "status": "success",
        "error": 0,
        "bits": bits,
        "length": size,
        "length_total": size,
        "total": size,
        "transferred": received,
        "transferred_bytes": received,
        "transferred_total": received,
        "progress_percent": pct,
        "num_index": 1,
        "num_total": 1,
        "preparing_percent": if pct == 100 { 100 } else { 0 },
        "local_copy_percent": if pct == 100 { 100 } else { 0 },
        "rest_sec": if pct == 100 { 0 } else { 5 },
        "rest_sec_total": if pct == 100 { 0 } else { 5 }
    })
}

async fn control_reply(
    mode: &'static str,
    state: Arc<MockState>,
    is_pause: bool,
) -> (StatusCode, Json<Value>) {
    match mode {
        "ok" => {
            state.paused.store(is_pause, Ordering::Relaxed);
            (StatusCode::OK, Json(json!({"status": "success"})))
        }
        "reject" => (
            StatusCode::OK,
            Json(json!({"status": "fail", "error": "cannot change state"})),
        ),
        "reject_code" => (
            StatusCode::OK,
            Json(json!({"status": "fail", "error_code": 0x80990015u32})),
        ),
        "404" => (StatusCode::NOT_FOUND, Json(json!({"status": "fail"}))),
        "405" => (
            StatusCode::METHOD_NOT_ALLOWED,
            Json(json!({"status": "fail"})),
        ),
        "timeout" => {
            tokio::time::sleep(Duration::from_millis(600)).await;
            (StatusCode::OK, Json(json!({"status": "success"})))
        }
        _ => unreachable!(),
    }
}

async fn spawn_mock(
    profile: Profile,
    state: Arc<MockState>,
    size: u64,
    offset: Option<u64>,
) -> u16 {
    let listener = TcpListener::bind((HOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let s1 = state.clone();
    let s2 = state.clone();
    let s3 = state.clone();
    let s4 = state.clone();
    let s5 = state.clone();
    let app = Router::new()
        .route(
            "/api/is_exists",
            post(|| async { Json(json!({"status":"success","exists":false})) }),
        )
        .route(
            "/api/status",
            get(move || async move {
                Json(json!({
                    "status": "success",
                    "service": "PS4 Remote Package Installer",
                    "author": "Ari",
                    "port": port,
                    "version": "3.58"
                }))
            }),
        )
        .route(
            "/api/install",
            post(move |Json(body): Json<Value>| {
                let s = s1.clone();
                async move {
                    let index = s.installs.fetch_add(1, Ordering::Relaxed);
                    let url = body["packages"][0].as_str().unwrap().to_owned();
                    if s.update_offset.is_some() {
                        // Abandon a redundant GET away from both the header and pause point.
                        let mut probe = client()
                            .get(&url)
                            .header("Range", "bytes=1048576-")
                            .send()
                            .await
                            .unwrap();
                        assert!(probe.chunk().await.unwrap().is_some());
                        drop(probe);
                    }
                    if index == 1 && s.base_confirmation {
                        assert_ne!(s.url.get(), Some(&url));
                        let data = client()
                            .get(&url)
                            .send()
                            .await
                            .unwrap()
                            .bytes()
                            .await
                            .unwrap();
                        assert_eq!(data.len() as u64, size);
                        return Json(json!({"status":"success","task_id":TASK_ID+1}));
                    }
                    let _ = s.url.set(url.clone());
                    // Serve initial prefix/setup bytes (whole file or promotion extent).
                    let first_end = offset.unwrap_or(size / 2);
                    let data = client()
                        .get(&url)
                        .header("Range", format!("bytes=0-{}", first_end - 1))
                        .send()
                        .await
                        .unwrap()
                        .bytes()
                        .await
                        .unwrap();
                    assert_eq!(data.len() as u64, first_end);
                    if s.rebase {
                        let start = first_end + MIB;
                        let prefix = client()
                            .get(&url)
                            .header("Range", format!("bytes={first_end}-{}", start - 1))
                            .send()
                            .await
                            .unwrap()
                            .bytes()
                            .await
                            .unwrap();
                        assert_eq!(prefix.len() as u64, MIB);
                        let mut body = client()
                            .get(&url)
                            .header("Range", format!("bytes={start}-"))
                            .send()
                            .await
                            .unwrap();
                        let mut read = 0;
                        while read < MIB + s.retained_extra {
                            read += body.chunk().await.unwrap().unwrap().len() as u64;
                        }
                        *s.open_body.lock().unwrap() = Some(body);
                    }
                    s.received.store(first_end, Ordering::Relaxed);
                    Json(json!({"status": "success", "task_id": TASK_ID}))
                }
            }),
        )
        .route(
            "/api/pause_task",
            post(move |Json(body): Json<Value>| {
                let s = s2.clone();
                async move {
                    assert_eq!(body["task_id"], TASK_ID);
                    s.pauses.fetch_add(1, Ordering::Relaxed);
                    let mode = *s.pause_mode.lock().unwrap();
                    if s.rebase {
                        drop(s.open_body.lock().unwrap().take());
                        tokio::time::sleep(Duration::from_millis(150)).await;
                    }
                    control_reply(mode, s, true).await
                }
            }),
        )
        .route(
            "/api/resume_task",
            post(move |Json(body): Json<Value>| {
                let s = s3.clone();
                async move {
                    assert_eq!(body["task_id"], TASK_ID);
                    s.resumes.fetch_add(1, Ordering::Relaxed);
                    let mode = *s.resume_mode.lock().unwrap();
                    let resume_num = s.resumes.load(Ordering::Relaxed);
                    let target = s.complete_on_resume_number.load(Ordering::Relaxed);
                    let should_complete = target == 0 || resume_num >= target;
                    let reply = control_reply(mode, s.clone(), false).await;
                    if mode == "ok" && should_complete && !s.completed.load(Ordering::Relaxed) {
                        // Fetch remaining range over the exact same callback URL.
                        let url = s.url.get().unwrap().clone();
                        let start = offset.unwrap_or(size / 2)
                            + if s.rebase {
                                2 * MIB + s.retained_extra
                            } else {
                                0
                            };
                        let data = client()
                            .get(&url)
                            .header("Range", format!("bytes={start}-{}", size - 1))
                            .send()
                            .await
                            .unwrap()
                            .bytes()
                            .await
                            .unwrap();
                        assert_eq!(data.len() as u64, size - start);
                        s.received.store(size, Ordering::Relaxed);
                        s.completed.store(true, Ordering::Relaxed);
                    }
                    reply
                }
            }),
        )
        .route(
            "/api/stop_task",
            post(move |Json(body): Json<Value>| {
                let s = s4.clone();
                async move {
                    assert_eq!(body["task_id"], TASK_ID);
                    s.stops.fetch_add(1, Ordering::Relaxed);
                    Json(json!({"status": "success"}))
                }
            }),
        )
        .route(
            "/api/get_task_progress",
            post(move |Json(body): Json<Value>| {
                let s = s5.clone();
                async move {
                    let wire = |v| progress_wire(profile, v);
                    if body["task_id"] == TASK_ID + 1 && s.base_confirmation {
                        if let Some(off) = s.update_offset {
                            s.successor_polls.fetch_add(1, Ordering::Relaxed);
                            return (
                                StatusCode::OK,
                                wire(progress_json(size - off, size - off, 394)),
                            );
                        }
                        let (n, word) = match s.successor_polls.fetch_add(1, Ordering::Relaxed) {
                            0 => (0, 394),
                            1 => (size, 398),
                            _ => (size, 403),
                        };
                        return (StatusCode::OK, wire(progress_json(n, size, word)));
                    }
                    assert_eq!(body["task_id"], TASK_ID);
                    let n = s.polls.fetch_add(1, Ordering::Relaxed);
                    if s.paused.load(Ordering::Relaxed)
                        && s.disconnect_while_paused.load(Ordering::Relaxed)
                    {
                        return (StatusCode::INTERNAL_SERVER_ERROR, wire(json!({})));
                    }
                    let reported_size = offset.map_or(size, |off| size - off);
                    if s.rebase {
                        let after = s.resumes.load(Ordering::Relaxed) > 0;
                        let left = reported_size - 2 * MIB - s.retained_extra;
                        let value =
                            if !after || s.resumed_polls.fetch_add(1, Ordering::Relaxed) == 0 {
                                progress_json(2 * MIB, reported_size, 909325834)
                            } else if s.resumed_polls.load(Ordering::Relaxed) == 2 {
                                progress_json(1572864, left, 909325834)
                            } else {
                                progress_json(left, left, 909325838)
                            };
                        return (StatusCode::OK, wire(value));
                    }
                    if s.paused.load(Ordering::Relaxed)
                        && s.complete_on_pause_check.swap(false, Ordering::Relaxed)
                    {
                        let url = s.url.get().unwrap().clone();
                        let start = offset.unwrap_or(size / 2);
                        let data = client()
                            .get(&url)
                            .header("Range", format!("bytes={start}-{}", size - 1))
                            .send()
                            .await
                            .unwrap()
                            .bytes()
                            .await
                            .unwrap();
                        assert_eq!(data.len() as u64, size - start);
                        s.completed.store(true, Ordering::Relaxed);
                        return (
                            StatusCode::OK,
                            wire(progress_json(reported_size, reported_size, 526)),
                        );
                    }
                    if s.base_confirmation {
                        let done = s.completed.load(Ordering::Relaxed);
                        let bits = if done
                            && s.resumed_polls.fetch_add(1, Ordering::Relaxed) > 0
                            && s.update_offset.is_none()
                        {
                            403
                        } else {
                            394
                        };
                        return (
                            StatusCode::OK,
                            wire(progress_json(
                                s.received.load(Ordering::Relaxed),
                                size,
                                bits,
                            )),
                        );
                    }
                    if s.completed.load(Ordering::Relaxed) {
                        return (
                            StatusCode::OK,
                            wire(progress_json(reported_size, reported_size, 526)),
                        );
                    }
                    let rec = if offset.is_some() {
                        if n == 0 { 0 } else { reported_size / 2 }
                    } else {
                        s.received.load(Ordering::Relaxed)
                    };
                    (StatusCode::OK, wire(progress_json(rec, reported_size, 522)))
                }
            }),
        );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    port
}

fn receiver(profile: Profile, port: u16, timeout_ms: u64, auto: bool) -> Receiver {
    Receiver::with_timeouts(
        HOST,
        SocketAddrV4::new(HOST, port),
        profile,
        Duration::from_millis(timeout_ms),
        Duration::from_millis(timeout_ms),
    )
    .unwrap()
    .with_automatic(auto)
}

#[tokio::test]
async fn interrupted_get_and_delayed_rebase_keep_logical_progress() {
    tokio::join!(
        interrupted_get_and_delayed_rebase_keep_logical_progress_for(Profile::Classic),
        interrupted_get_and_delayed_rebase_keep_logical_progress_for(Profile::Rawblue)
    );
}
async fn interrupted_get_and_delayed_rebase_keep_logical_progress_for(profile: Profile) {
    let (size, offset) = (32 * MIB, MIB);
    for (auto, extra, logging) in [
        (true, 0, false),
        (true, 0, true),
        (true, 196608, true),
        (false, 196608, false),
    ] {
        let state = Arc::new(MockState {
            pause_mode: Mutex::new("ok"),
            resume_mode: Mutex::new("ok"),
            rebase: true,
            retained_extra: extra,
            ..Default::default()
        });
        let port = spawn_mock(profile, state.clone(), size, Some(offset)).await;
        let (_cancel, cancel_rx) = oneshot::channel();
        let (tx, rx) = mpsc::channel(4);
        let mut sent = false;
        let mut resumed = false;
        let mut logical = false;
        let mut terminal = Report::default();
        let mut last = 0;
        let (_dir, p) = super::patch::patch((size, offset), 0x62300000);
        let mut r = receiver(profile, port, 8000, auto);
        let e = Evidence::new(size);
        if logging {
            r = r.with_evidence(e.clone()).with_diagnostics(|_| {});
        }
        run_controlled(r, p, cancel_rx, rx, |r| {
            if r.stage == Stage::Tracking && !sent {
                sent = true;
                tx.try_send(Control::Pause).unwrap();
            }
            if r.stage == Stage::Paused && !resumed {
                assert_eq!(r.rate, 0);
                resumed = true;
                tx.try_send(Control::Resume).unwrap();
            }
            if let Some(p) = r.progress {
                let now = p.received.unwrap();
                assert!(now >= last);
                last = now;
                assert_eq!(p.total, Some(size - offset));
                if now == 2 * MIB + extra + 1572864 {
                    logical = true;
                    assert_eq!(p.eta, Some(5));
                }
            }
            terminal = r;
        })
        .await;
        assert!(logical);
        assert_eq!(terminal.task_id, Some(TASK_ID));
        assert_eq!(terminal.stage, Stage::ReportedComplete);
        assert_eq!(terminal.advance, auto, "{terminal:?}");
        assert_eq!(state.installs.load(Ordering::Relaxed), 1);
        assert_eq!(state.resumes.load(Ordering::Relaxed), 1);
        assert_eq!(state.pauses.load(Ordering::Relaxed), 1);
    }
}

#[tokio::test]
async fn pause_and_resume_preserves_task_coverage_and_auto_advances() {
    tokio::join!(
        pause_and_resume_preserves_task_coverage_and_auto_advances_for(Profile::Classic),
        pause_and_resume_preserves_task_coverage_and_auto_advances_for(Profile::Rawblue)
    );
}
async fn pause_and_resume_preserves_task_coverage_and_auto_advances_for(profile: Profile) {
    let (_d, pkg) = fixture(SIZE);
    let state = Arc::new(MockState {
        pause_mode: Mutex::new("ok"),
        resume_mode: Mutex::new("ok"),
        ..Default::default()
    });
    let port = spawn_mock(profile, state.clone(), SIZE, None).await;
    let (_cancel_tx, cancel_rx) = oneshot::channel();
    let (ctrl_tx, ctrl_rx) = mpsc::channel(8);
    let sent_pause = Arc::new(AtomicBool::new(false));
    let sent_resume = Arc::new(AtomicBool::new(false));
    let mut saw_pausing = false;
    let mut saw_paused = false;
    let mut saw_resuming = false;
    let mut paused_rate = None;
    let mut terminal = Report::default();
    let sp = sent_pause.clone();
    let sr = sent_resume.clone();
    let ctrl = ctrl_tx.clone();
    run_controlled(
        receiver(profile, port, 4000, true),
        pkg,
        cancel_rx,
        ctrl_rx,
        |r| {
            if r.stage == Stage::Tracking && !sp.swap(true, Ordering::Relaxed) {
                let _ = ctrl.try_send(Control::Pause);
            }
            if r.stage == Stage::Pausing {
                saw_pausing = true;
            }
            if r.stage == Stage::Paused {
                saw_paused = true;
                paused_rate = Some(r.rate);
                if !sr.swap(true, Ordering::Relaxed) {
                    // Duplicate Pause while already Paused must be ignored.
                    let _ = ctrl.try_send(Control::Pause);
                    let _ = ctrl.try_send(Control::Resume);
                }
            }
            if r.stage == Stage::Resuming {
                saw_resuming = true;
            }
            terminal = r;
        },
    )
    .await;
    assert!(saw_pausing && saw_paused && saw_resuming);
    assert_eq!(paused_rate, Some(0));
    assert_eq!(state.installs.load(Ordering::Relaxed), 1);
    assert_eq!(state.pauses.load(Ordering::Relaxed), 1);
    assert_eq!(state.resumes.load(Ordering::Relaxed), 1);
    assert_eq!(terminal.task_id, Some(TASK_ID));
    assert_eq!(terminal.stage, Stage::ReportedComplete);
    assert_eq!(terminal.served, SIZE);
    assert!(terminal.advance, "{terminal:?}");
    assert!(terminal.control_fault.is_none());
}

async fn twice_paused_base(
    profile: Profile,
    pkg: Package,
    base_confirmation: bool,
) -> (Report, u16, Arc<MockState>) {
    let state = Arc::new(MockState {
        pause_mode: Mutex::new("ok"),
        resume_mode: Mutex::new("ok"),
        complete_on_resume_number: AtomicU64::new(2),
        base_confirmation,
        ..Default::default()
    });
    let port = spawn_mock(profile, state.clone(), SIZE, None).await;
    let (_cancel_tx, cancel_rx) = oneshot::channel();
    let (ctrl_tx, ctrl_rx) = mpsc::channel(8);
    let mut first_terminal = None;
    let pause_sent = Arc::new(AtomicU64::new(0));
    let resume_sent = Arc::new(AtomicU64::new(0));
    let mut terminal = Report::default();
    let ps = pause_sent.clone();
    let rs = resume_sent.clone();
    let ctrl = ctrl_tx.clone();
    run_controlled(
        receiver(profile, port, 4000, true),
        pkg,
        cancel_rx,
        ctrl_rx,
        |r| {
            if r.stage == Stage::Draining {
                first_terminal.get_or_insert_with(std::time::Instant::now);
            }
            if r.stage == Stage::Tracking && ps.load(Ordering::Relaxed) < 2 {
                let p = ps.load(Ordering::Relaxed);
                let res = rs.load(Ordering::Relaxed);
                if p == res {
                    ps.fetch_add(1, Ordering::Relaxed);
                    let _ = ctrl.try_send(Control::Pause);
                }
            }
            if r.stage == Stage::Paused {
                let p = ps.load(Ordering::Relaxed);
                let res = rs.load(Ordering::Relaxed);
                if res < p {
                    rs.fetch_add(1, Ordering::Relaxed);
                    let _ = ctrl.try_send(Control::Resume);
                }
            }
            terminal = r;
        },
    )
    .await;
    assert_eq!(state.installs.load(Ordering::Relaxed), 1);
    assert_eq!(state.pauses.load(Ordering::Relaxed), 2);
    assert_eq!(state.resumes.load(Ordering::Relaxed), 2);
    assert_eq!(terminal.task_id, Some(TASK_ID));
    assert_eq!(terminal.stage, Stage::ReportedComplete);
    assert!(terminal.advance);

    if base_confirmation {
        assert_eq!(state.resumed_polls.load(Ordering::Relaxed), 2);
        assert!(first_terminal.unwrap().elapsed() >= Duration::from_secs(4));
    }
    (terminal, port, state)
}

#[tokio::test]
async fn resumed_base_394_then_403_waits_for_confirmation_before_next_row() {
    let mut queue = crate::queue::Queue::default();
    let (d1, _) = fixture(SIZE);
    let (d2, _) = fixture(SIZE);
    queue
        .append(vec![
            PackageRef::inspect(&d1.path().join("example.PKG")).unwrap(),
            PackageRef::inspect(&d2.path().join("example.PKG")).unwrap(),
        ])
        .unwrap();
    let first = queue
        .begin(queue.revision, false)
        .unwrap()
        .reopen()
        .unwrap();
    let (terminal, port, state) = twice_paused_base(Profile::Rawblue, first, true).await;
    queue.update(terminal);
    assert!(queue.can_advance(terminal));
    let second = queue.begin(queue.revision, true).unwrap().reopen().unwrap();
    assert_eq!(queue.active, Some(queue.rows()[1].id));
    let (_tx, rx) = oneshot::channel();
    let mut last = Report::default();
    run(
        receiver(Profile::Rawblue, port, 4000, true),
        second,
        rx,
        |r| last = r,
    )
    .await;
    queue.update(last);
    assert_eq!(last.task_id, Some(TASK_ID + 1));
    assert!(last.advance);
    assert!(!queue.can_advance(last));
    assert_eq!(queue.summary().completed, 2);
    assert_eq!(state.installs.load(Ordering::Relaxed), 2);
    assert_eq!(state.successor_polls.load(Ordering::Relaxed), 3);
}

#[tokio::test]
async fn multiple_pause_resume_cycles_and_stop_after_current_while_paused() {
    tokio::join!(
        multiple_pause_resume_cycles_and_stop_after_current_while_paused_for(Profile::Classic),
        multiple_pause_resume_cycles_and_stop_after_current_while_paused_for(Profile::Rawblue)
    );
}
async fn multiple_pause_resume_cycles_and_stop_after_current_while_paused_for(profile: Profile) {
    let (_dir, pkg) = fixture(SIZE);
    let (terminal, _, _) = twice_paused_base(profile, pkg, false).await;
    // Stop After Current requested while paused still blocks queue advancement.
    let mut queue = crate::queue::Queue::default();
    let (d1, _) = fixture(SIZE);
    let (d2, _) = fixture(SIZE);
    queue
        .append(vec![
            PackageRef::inspect(&d1.path().join("example.PKG")).unwrap(),
            PackageRef::inspect(&d2.path().join("example.PKG")).unwrap(),
        ])
        .unwrap();
    let _ = queue.begin(queue.revision, false).unwrap();
    queue.stop_after();
    queue.update(terminal);
    assert!(!queue.can_advance(terminal));
}

#[tokio::test]
async fn resume_rejection_and_timeout_fail_safely() {
    tokio::join!(
        resume_rejection_and_timeout_fail_safely_for(Profile::Classic),
        resume_rejection_and_timeout_fail_safely_for(Profile::Rawblue)
    );
}
async fn resume_rejection_and_timeout_fail_safely_for(profile: Profile) {
    for (mode, expect_timeout) in [("reject", false), ("404", false), ("timeout", true)] {
        let (_d, pkg) = fixture(SIZE);
        let state = Arc::new(MockState {
            pause_mode: Mutex::new("ok"),
            resume_mode: Mutex::new(mode),
            ..Default::default()
        });
        let port = spawn_mock(profile, state.clone(), SIZE, None).await;
        let (cancel_tx, cancel_rx) = oneshot::channel();
        let (ctrl_tx, ctrl_rx) = mpsc::channel(4);
        let cancel_slot = Arc::new(Mutex::new(Some(cancel_tx)));
        let paused = Arc::new(AtomicBool::new(false));
        let resumed = Arc::new(AtomicBool::new(false));
        let mut saw_fault = None;
        let mut stayed_paused = false;
        let mut terminal = Report::default();
        let pflag = paused.clone();
        let rflag = resumed.clone();
        let ctrl = ctrl_tx.clone();
        run_controlled(
            receiver(profile, port, if expect_timeout { 300 } else { 4000 }, true),
            pkg,
            cancel_rx,
            ctrl_rx,
            |r| {
                if r.stage == Stage::Tracking && !pflag.swap(true, Ordering::Relaxed) {
                    let _ = ctrl.try_send(Control::Pause);
                }
                if r.stage == Stage::Paused && !rflag.swap(true, Ordering::Relaxed) {
                    let _ = ctrl.try_send(Control::Resume);
                } else if r.stage == Stage::Paused && r.control_fault.is_some() {
                    stayed_paused = true;
                    saw_fault = r.control_fault;
                    if let Some(tx) = cancel_slot.lock().unwrap().take() {
                        let _ = tx.send(());
                    }
                }
                terminal = r;
            },
        )
        .await;
        assert!(stayed_paused, "{mode}");
        if expect_timeout {
            assert_eq!(saw_fault, Some(Fault::Timeout));
        } else if mode == "404" {
            assert_eq!(saw_fault, Some(Fault::Unsupported));
        } else {
            assert_eq!(saw_fault, Some(Fault::Rejected));
        }
        assert_eq!(state.installs.load(Ordering::Relaxed), 1);
        assert_eq!(terminal.stage, Stage::Stopped);
        assert!(!terminal.advance);
    }
}

#[tokio::test]
async fn patch_pause_resume_preserves_evidence_and_auto_advances() {
    tokio::join!(
        patch_pause_resume_preserves_evidence_and_auto_advances_for(Profile::Classic),
        patch_pause_resume_preserves_evidence_and_auto_advances_for(Profile::Rawblue)
    );
}
async fn patch_pause_resume_preserves_evidence_and_auto_advances_for(profile: Profile) {
    let size = 7_143_424u64;
    let offset = 3_145_728u64;
    let (_d, p) = fixture(size);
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
        (0x78, 0x62300000),
        (0x7c, offset as u32),
        (0x404, 1),
    ] {
        h[pos..pos + 4].copy_from_slice(&n.to_be_bytes());
    }
    let path = _d.path().join("example.PKG");
    File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .write_all(&h)
        .unwrap();
    let pkg = Package::open(&path).unwrap();
    assert_eq!(pkg.patch_offset(), Some(offset));
    let state = Arc::new(MockState {
        pause_mode: Mutex::new("ok"),
        resume_mode: Mutex::new("ok"),
        ..Default::default()
    });
    let port = spawn_mock(profile, state.clone(), size, Some(offset)).await;
    let (_cancel_tx, cancel_rx) = oneshot::channel();
    let (ctrl_tx, ctrl_rx) = mpsc::channel(4);
    let sent_pause = Arc::new(AtomicBool::new(false));
    let sent_resume = Arc::new(AtomicBool::new(false));
    let mut terminal = Report::default();
    let sp = sent_pause.clone();
    let sr = sent_resume.clone();
    let ctrl = ctrl_tx.clone();
    let evidence = Evidence::new(size);
    run_controlled(
        receiver(profile, port, 4000, true).with_evidence(evidence.clone()),
        pkg,
        cancel_rx,
        ctrl_rx,
        |r| {
            if r.stage == Stage::Tracking && !sp.swap(true, Ordering::Relaxed) {
                let _ = ctrl.try_send(Control::Pause);
            }
            if r.stage == Stage::Paused && !sr.swap(true, Ordering::Relaxed) {
                let _ = ctrl.try_send(Control::Resume);
            }
            terminal = r;
        },
    )
    .await;
    assert_eq!(state.installs.load(Ordering::Relaxed), 1);
    assert_eq!(state.pauses.load(Ordering::Relaxed), 1);
    assert_eq!(state.resumes.load(Ordering::Relaxed), 1);
    assert_eq!(terminal.stage, Stage::ReportedComplete);
    assert_eq!(terminal.served, size);
    assert!(
        terminal.advance,
        "{}",
        evidence.summary(true, Some(terminal))
    );
}

#[tokio::test]
async fn unsupported_and_rejected_pause_keep_transfer_running() {
    tokio::join!(
        unsupported_and_rejected_pause_keep_transfer_running_for(Profile::Classic),
        unsupported_and_rejected_pause_keep_transfer_running_for(Profile::Rawblue)
    );
}
async fn unsupported_and_rejected_pause_keep_transfer_running_for(profile: Profile) {
    for (mode, expect_unsupported) in [
        ("404", true),
        ("405", true),
        ("reject", false),
        ("reject_code", false),
    ] {
        let (_d, pkg) = fixture(SIZE);
        let state = Arc::new(MockState {
            pause_mode: Mutex::new(mode),
            resume_mode: Mutex::new("ok"),
            ..Default::default()
        });
        let port = spawn_mock(profile, state.clone(), SIZE, None).await;
        let (_cancel_tx, cancel_rx) = oneshot::channel();
        let (ctrl_tx, ctrl_rx) = mpsc::channel(4);
        let sent = Arc::new(AtomicBool::new(false));
        let mut saw_fault = None;
        let mut saw_unsupported = None;
        let mut terminal = Report::default();
        let s = state.clone();
        let flag = sent.clone();
        let ctrl = ctrl_tx.clone();
        run_controlled(
            receiver(profile, port, 4000, true),
            pkg,
            cancel_rx,
            ctrl_rx,
            |r| {
                if r.stage == Stage::Tracking && !flag.swap(true, Ordering::Relaxed) {
                    let _ = ctrl.try_send(Control::Pause);
                }
                if r.control_fault.is_some() && saw_fault.is_none() {
                    saw_fault = r.control_fault;
                    saw_unsupported = r.pause_supported;
                    // Complete the transfer after the rejected/unsupported pause.
                    let url = s.url.get().unwrap().clone();
                    let st = s.clone();
                    tokio::spawn(async move {
                        let _ = client()
                            .get(&url)
                            .header("Range", format!("bytes={}-{}", SIZE / 2, SIZE - 1))
                            .send()
                            .await
                            .unwrap()
                            .bytes()
                            .await
                            .unwrap();
                        st.received.store(SIZE, Ordering::Relaxed);
                        st.completed.store(true, Ordering::Relaxed);
                    });
                }
                terminal = r;
            },
        )
        .await;
        assert_eq!(state.installs.load(Ordering::Relaxed), 1);
        assert_eq!(terminal.stage, Stage::ReportedComplete, "{mode}");
        if expect_unsupported {
            assert_eq!(saw_fault, Some(Fault::Unsupported), "{mode}");
            assert_eq!(saw_unsupported, Some(false), "{mode}");
        } else {
            assert!(
                matches!(saw_fault, Some(Fault::Rejected | Fault::RejectedCode(_))),
                "{mode}: {saw_fault:?}"
            );
            assert_eq!(saw_unsupported, None, "{mode}");
        }
    }
}

#[tokio::test]
async fn ambiguous_pause_timeout_reconciles_and_blocks_auto_advance() {
    tokio::join!(
        ambiguous_pause_timeout_reconciles_and_blocks_auto_advance_for(Profile::Classic),
        ambiguous_pause_timeout_reconciles_and_blocks_auto_advance_for(Profile::Rawblue)
    );
}
async fn ambiguous_pause_timeout_reconciles_and_blocks_auto_advance_for(profile: Profile) {
    let (_d, pkg) = fixture(SIZE);
    let state = Arc::new(MockState {
        pause_mode: Mutex::new("timeout"),
        resume_mode: Mutex::new("ok"),
        ..Default::default()
    });
    let port = spawn_mock(profile, state.clone(), SIZE, None).await;
    let (_cancel_tx, cancel_rx) = oneshot::channel();
    let (ctrl_tx, ctrl_rx) = mpsc::channel(4);
    let sent = Arc::new(AtomicBool::new(false));
    let triggered_finish = Arc::new(AtomicBool::new(false));
    let mut terminal = Report::default();
    let s = state.clone();
    let flag = sent.clone();
    let fin = triggered_finish.clone();
    let ctrl = ctrl_tx.clone();
    run_controlled(
        receiver(profile, port, 300, true),
        pkg,
        cancel_rx,
        ctrl_rx,
        |r| {
            if r.stage == Stage::Tracking && !flag.swap(true, Ordering::Relaxed) {
                let _ = ctrl.try_send(Control::Pause);
            }
            if r.control_fault.is_some() && !fin.swap(true, Ordering::Relaxed) {
                let url = s.url.get().unwrap().clone();
                let st = s.clone();
                tokio::spawn(async move {
                    let _ = client()
                        .get(&url)
                        .header("Range", format!("bytes={}-{}", SIZE / 2, SIZE - 1))
                        .send()
                        .await
                        .unwrap()
                        .bytes()
                        .await
                        .unwrap();
                    st.received.store(SIZE, Ordering::Relaxed);
                    st.completed.store(true, Ordering::Relaxed);
                });
            }
            terminal = r;
        },
    )
    .await;
    assert_eq!(state.installs.load(Ordering::Relaxed), 1);
    assert_eq!(terminal.stage, Stage::ReportedComplete);
    assert_eq!(terminal.control_fault, Some(Fault::Timeout));
    assert!(
        !terminal.advance,
        "ambiguous pause must prevent automatic advancement"
    );
}

#[tokio::test]
async fn cancel_while_paused_stops_existing_task() {
    tokio::join!(
        cancel_while_paused_stops_existing_task_for(Profile::Classic),
        cancel_while_paused_stops_existing_task_for(Profile::Rawblue)
    );
}
async fn cancel_while_paused_stops_existing_task_for(profile: Profile) {
    let (_d, pkg) = fixture(SIZE);
    let state = Arc::new(MockState {
        pause_mode: Mutex::new("ok"),
        resume_mode: Mutex::new("ok"),
        ..Default::default()
    });
    let port = spawn_mock(profile, state.clone(), SIZE, None).await;
    let (cancel_tx, cancel_rx) = oneshot::channel();
    let (ctrl_tx, ctrl_rx) = mpsc::channel(4);
    let cancel_slot = Arc::new(Mutex::new(Some(cancel_tx)));
    let sent = Arc::new(AtomicBool::new(false));
    let mut terminal = Report::default();
    let flag = sent.clone();
    let ctrl = ctrl_tx.clone();
    run_controlled(
        receiver(profile, port, 4000, true),
        pkg,
        cancel_rx,
        ctrl_rx,
        |r| {
            if r.stage == Stage::Tracking && !flag.swap(true, Ordering::Relaxed) {
                let _ = ctrl.try_send(Control::Pause);
            }
            if r.stage == Stage::Paused
                && let Some(tx) = cancel_slot.lock().unwrap().take()
            {
                let _ = tx.send(());
            }
            terminal = r;
        },
    )
    .await;
    assert_eq!(state.installs.load(Ordering::Relaxed), 1);
    assert_eq!(state.pauses.load(Ordering::Relaxed), 1);
    assert_eq!(state.stops.load(Ordering::Relaxed), 1);
    assert_eq!(terminal.stage, Stage::Stopped);
    assert_eq!(terminal.fault, Some(Fault::Cancelled));
}

#[tokio::test]
async fn completion_racing_with_pause_still_completes_cleanly() {
    tokio::join!(
        completion_racing_with_pause_still_completes_cleanly_for(Profile::Classic),
        completion_racing_with_pause_still_completes_cleanly_for(Profile::Rawblue)
    );
}
async fn completion_racing_with_pause_still_completes_cleanly_for(profile: Profile) {
    let (_d, pkg) = fixture(SIZE);
    let state = Arc::new(MockState {
        pause_mode: Mutex::new("ok"),
        resume_mode: Mutex::new("ok"),
        complete_on_pause_check: AtomicBool::new(true),
        ..Default::default()
    });
    let port = spawn_mock(profile, state.clone(), SIZE, None).await;
    let (_cancel_tx, cancel_rx) = oneshot::channel();
    let (ctrl_tx, ctrl_rx) = mpsc::channel(4);
    let sent = Arc::new(AtomicBool::new(false));
    let mut terminal = Report::default();
    let flag = sent.clone();
    let ctrl = ctrl_tx.clone();
    run_controlled(
        receiver(profile, port, 4000, true),
        pkg,
        cancel_rx,
        ctrl_rx,
        |r| {
            if r.stage == Stage::Tracking && !flag.swap(true, Ordering::Relaxed) {
                let _ = ctrl.try_send(Control::Pause);
            }
            terminal = r;
        },
    )
    .await;
    assert_eq!(state.installs.load(Ordering::Relaxed), 1);
    assert_eq!(terminal.stage, Stage::ReportedComplete);
    assert_eq!(terminal.served, SIZE);
    assert!(terminal.advance);
}

#[tokio::test]
async fn disconnect_while_paused_stays_paused_and_allows_cancel() {
    tokio::join!(
        disconnect_while_paused_stays_paused_and_allows_cancel_for(Profile::Classic),
        disconnect_while_paused_stays_paused_and_allows_cancel_for(Profile::Rawblue)
    );
}
async fn disconnect_while_paused_stays_paused_and_allows_cancel_for(profile: Profile) {
    let (_d, pkg) = fixture(SIZE);
    let state = Arc::new(MockState {
        pause_mode: Mutex::new("ok"),
        resume_mode: Mutex::new("ok"),
        disconnect_while_paused: AtomicBool::new(true),
        ..Default::default()
    });
    let port = spawn_mock(profile, state.clone(), SIZE, None).await;
    let (cancel_tx, cancel_rx) = oneshot::channel();
    let (ctrl_tx, ctrl_rx) = mpsc::channel(4);
    let cancel_slot = Arc::new(Mutex::new(Some(cancel_tx)));
    let sent = Arc::new(AtomicBool::new(false));
    let mut saw_disconnect_fault = None;
    let mut terminal = Report::default();
    let flag = sent.clone();
    let ctrl = ctrl_tx.clone();
    run_controlled(
        receiver(profile, port, 4000, true),
        pkg,
        cancel_rx,
        ctrl_rx,
        |r| {
            if r.stage == Stage::Tracking && !flag.swap(true, Ordering::Relaxed) {
                let _ = ctrl.try_send(Control::Pause);
            }
            if r.stage == Stage::Paused && r.control_fault.is_some() {
                saw_disconnect_fault = r.control_fault;
                if let Some(tx) = cancel_slot.lock().unwrap().take() {
                    let _ = tx.send(());
                }
            }
            terminal = r;
        },
    )
    .await;
    assert!(saw_disconnect_fault.is_some());
    assert_eq!(terminal.stage, Stage::Stopped);
    assert_eq!(terminal.fault, Some(Fault::Cancelled));
    assert!(!terminal.advance);
}

#[tokio::test]
async fn interrupted_get_does_not_block_resumed_base_or_immediate_update() {
    let size = 32 * MIB;
    let state = Arc::new(MockState {
        pause_mode: Mutex::new("ok"),
        resume_mode: Mutex::new("ok"),
        base_confirmation: true,
        update_offset: Some(MIB),
        ..Default::default()
    });
    let port = spawn_mock(Profile::Classic, state.clone(), size, None).await;
    let mut queue = crate::queue::Queue::default();
    let dirs = [
        fixture(size).0,
        super::patch::patch((size, MIB), 0x62300000).0,
        fixture(SIZE).0,
    ];
    for dir in &dirs {
        queue
            .append(vec![
                PackageRef::inspect(&dir.path().join("example.PKG")).unwrap(),
            ])
            .unwrap();
    }
    for i in 0..2 {
        let pkg = queue
            .begin(queue.revision, i != 0)
            .unwrap()
            .reopen()
            .unwrap();
        let (_cancel, rx) = oneshot::channel();
        let (tx, ctrl) = mpsc::channel(4);
        let e = Evidence::new(size);
        let mut last = Report::default();
        let mut sent = false;
        let mut resumed = false;
        let r = receiver(Profile::Classic, port, 8000, true)
            .with_evidence(e.clone())
            .with_diagnostics(|_| {});
        run_controlled(r, pkg, rx, ctrl, |r| {
            if i == 0 && r.stage == Stage::Tracking && !sent {
                sent = true;
                tx.try_send(Control::Pause).unwrap();
            }
            if r.stage == Stage::Paused && !resumed {
                assert_eq!(r.progress.unwrap().received, Some(size / 2));
                resumed = true;
                tx.try_send(Control::Resume).unwrap();
            }
            last = r;
        })
        .await;
        queue.update(last);
        let diag = e.summary(true, Some(last));
        assert!(queue.can_advance(last), "{diag}");
        assert_eq!(last.task_id, Some(TASK_ID + i));
        for field in ["missing=0", "interrupted=1", "drain=ok", "first_veto=none"] {
            assert!(diag.contains(field), "{diag}");
        }
    }
    assert_eq!(state.installs.load(Ordering::Relaxed), 2);
    assert_eq!(state.pauses.load(Ordering::Relaxed), 1);
    assert_eq!(state.resumes.load(Ordering::Relaxed), 1);
    assert_eq!(state.resumed_polls.load(Ordering::Relaxed), 2);
    assert_eq!(state.successor_polls.load(Ordering::Relaxed), 2);
}
