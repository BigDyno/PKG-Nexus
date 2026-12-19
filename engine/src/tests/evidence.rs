use super::*;
use crate::diagnostics::Trace;
use std::time::Instant;

#[tokio::test]
async fn repeated_prefix_never_substitutes_for_coverage() {
    for (copies, wrong_path) in [(2, false), (1, false), (2, true)] {
        let app = Router::new()
            .route(
                "/api/is_exists",
                post(|| async { Json(json!({"status":"success","exists":false})) }),
            )
            .route(
                "/api/install",
                post(move |Json(body): Json<Value>| async move {
                    let url = body["packages"][0].as_str().unwrap();
                    let c = client();
                    for _ in 0..copies {
                        let data = c
                            .get(url)
                            .header("Range", "bytes=0-1023")
                            .send()
                            .await
                            .unwrap()
                            .bytes()
                            .await
                            .unwrap();
                        assert_eq!(data.len(), 1024);
                    }
                    if wrong_path {
                        assert_eq!(c.get(format!("{url}x")).send().await.unwrap().status(), 404)
                    }
                    Json(json!({"status":"success","task_id":1}))
                }),
            )
            .route(
                "/api/get_task_progress",
                post(|| async { Json(terminal(2048)) }),
            );
        let e = Evidence::new(2048);
        let r = probe_server(app, Profile::Rawblue)
            .await
            .with_automatic(true)
            .with_evidence(e.clone());
        let (_d, p) = fixture(2048);
        let (_tx, rx) = oneshot::channel();
        let mut report = Report::default();
        run(r, p, rx, |p| report = p).await;
        let s = e.summary(true, Some(report));
        assert!(!report.advance, "{s}");
        assert!(s.contains("produced unique=1024 missing=1024"));
        assert_eq!(s.contains("insufficient_http_bytes"), copies == 1);
        assert_eq!(s.contains("callback_404"), wrong_path);
    }
}

async fn attempt(size: u64, auto: bool, replies: Vec<Value>) -> (Report, String) {
    let (_dir, pkg) = fixture(size);
    let (r, calls) = queue::sized_mock(Profile::Rawblue, replies, size as usize).await;
    let e = Evidence::new(size);
    let (_tx, rx) = oneshot::channel();
    let mut report = Report::default();
    run(
        r.with_evidence(e.clone()).with_automatic(auto),
        pkg,
        rx,
        |p| report = p,
    )
    .await;
    assert_eq!(calls.lock().unwrap().len(), 1);
    (report, e.summary(auto, Some(report)))
}

fn terminal(n: u64) -> Value {
    json!({"status":"success","error":0,"length_total":n,"transferred_total":n,"progress_percent":100})
}

#[tokio::test]
async fn full_clean_coverage_never_overrides_short_receiver_pair() {
    let (r, s) = attempt(7_143_424, true, vec![terminal(3_997_696)]).await;
    assert_eq!(r.stage, Stage::ReportedComplete);
    assert!(!r.advance);
    for field in [
        "receiver_byte_mismatch",
        "produced unique=7143424",
        "reliable=true",
        "drain=ok",
        "polls=2",
    ] {
        assert!(s.contains(field), "{s}");
    }
    for label in ["terminal:", "confirmation:"] {
        let sample = s
            .lines()
            .find(|line| line.trim_start().starts_with(label))
            .unwrap();
        assert!(
            sample.contains("length_total=3997696") && sample.contains("transferred_total=3997696")
        );
    }
}

#[tokio::test]
async fn conflicting_aliases_preserve_original_precedence_and_redact_text() {
    let v = json!({"status":"success","error":0,"bits":526,"length_total":2048,"transferred_total":2048,
        "length":1024,"transferred":512,"transferred_bytes":256,"total":1024,"total_size":1536,
        "rest_sec_total":0,"rest_sec":0,"num_index":1,"num_total":1,"preparing_percent":100,
        "local_copy_percent":100,"progress_percent":99,"title":"sensitive-name","url":"http://192.168.1.1/secret.pkg"});
    let (r, s) = attempt(2048, true, vec![v]).await;
    assert!(!r.advance && r.progress.unwrap().received == Some(2048));
    for field in [
        "transferred=512",
        "transferred_bytes=256",
        "total_size=1536",
        "progress_percent=99",
        "num_index=1",
        "bits=526",
        "engine=false",
    ] {
        assert!(s.contains(field), "{s}");
    }
    for text in ["sensitive", "192.168", "secret", "task_id", "http://"] {
        assert!(!s.contains(text))
    }
}

#[tokio::test]
async fn delayed_fault_and_missing_counters_remain_vetoes() {
    let (r, s) = attempt(
        2048,
        true,
        vec![terminal(2048), json!({"status":"success","error":-8})],
    )
    .await;
    assert!(matches!(r.fault, Some(Fault::ConsoleError(_))) && !r.advance);
    assert!(s.contains("confirmation: error=-8") && s.contains("drain=not_started"));
    let (r, s) = attempt(
        2048,
        true,
        vec![json!({"status":"success","progress_percent":100})],
    )
    .await;
    assert!(!r.advance && s.contains("missing_receiver_counters"));
}

#[tokio::test]
async fn manual_mode_remains_one_poll() {
    let (r, s) = attempt(2048, false, vec![terminal(2048)]).await;
    assert!(!r.advance && s.contains("manual_mode") && s.contains("polls=1"));
}

async fn listener(size: u64, enabled: bool) -> (TempDir, Server, Evidence) {
    let (d, p) = fixture(size);
    let e = if enabled {
        Evidence::new(size)
    } else {
        Evidence::default()
    };
    let server = Server::listen(HOST, HOST, p, Trace::default(), e.clone())
        .await
        .unwrap();
    (d, server, e)
}

#[tokio::test]
async fn concurrent_normalized_ranges_and_statuses() {
    let (_d, mut server, e) = listener(8192, true).await;
    let c = client();
    let url = &server.url;
    c.head(url).send().await.unwrap();
    for r in ["bytes=9999-", "bytes=0-1,3-4"] {
        assert_eq!(
            c.get(url).header("Range", r).send().await.unwrap().status(),
            416
        );
    }
    assert_eq!(c.get(format!("{url}x")).send().await.unwrap().status(), 404);
    assert_eq!(c.post(url).send().await.unwrap().status(), 405);
    let c = &c;
    let get = |r: &'static str| async move {
        c.get(url)
            .header("Range", r)
            .send()
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap()
            .len()
    };
    assert_eq!(get("bytes=-2048").await, 2048);
    assert_eq!(
        tokio::join!(
            get("bytes=2048-7000"),
            get("bytes=0-4095"),
            get("bytes=6144-9999")
        ),
        (4953, 4096, 2048)
    );
    server.drain().await.unwrap();
    let s = e.summary(true, None);
    for field in [
        "first=[(6144, 8192)",
        "produced unique=8192",
        "overlap=4953",
        "HEAD=1",
        "[1, 4, 1, 1, 2]",
        "reliable=true",
    ] {
        assert!(s.contains(field), "{s}");
    }
}

#[tokio::test]
async fn truncated_get_is_never_clean() {
    let (_d, mut server, e) = listener(128 << 20, true).await;
    let mut response = client().get(&server.url).send().await.unwrap();
    assert!(!response.chunk().await.unwrap().unwrap().is_empty());
    drop(response);
    server.drain().await.unwrap();
    let s = e.summary(false, None);
    assert!(server.bytes() > 0 && server.bytes() < 128 << 20);
    assert!(
        s.contains(&format!("produced unique={} ", server.bytes()))
            && s.contains("partial=1")
            && s.contains("interrupted=1"),
        "{s}"
    );
}

#[tokio::test]
async fn capacity_exhaustion_does_not_stop_serving() {
    let (_d, mut server, e) = listener(8192, true).await;
    let c = client();
    for i in 0..1025 {
        let start = i * 2;
        let body = c
            .get(&server.url)
            .header("Range", format!("bytes={start}-{start}"))
            .send()
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        assert_eq!(body.len(), 1);
    }
    assert_eq!(
        c.get(&server.url)
            .send()
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap()
            .len(),
        8192
    );
    server.drain().await.unwrap();
    assert!(
        e.summary(true, None)
            .contains("reliable=false capacity_exhausted=true")
    );
}

// Run this test alone in separate release processes to measure CPU and working set.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "local loopback performance comparison"]
async fn coverage_benchmark() {
    let enabled = std::env::var_os("NEXUS_BENCH_TRACK").is_some();
    let (_d, mut server, e) = listener(256 << 20, enabled).await;
    let c = client();
    let url = &server.url;
    let c = &c;
    let get = |a: u64, len: u64| async move {
        let mut response = c
            .get(url)
            .header("Range", format!("bytes={a}-{}", a + len - 1))
            .send()
            .await
            .unwrap();
        let mut n = 0;
        while let Some(chunk) = response.chunk().await.unwrap() {
            n += chunk.len() as u64
        }
        assert_eq!(n, len);
    };
    let start = Instant::now();
    for _ in 0..4 {
        for i in 0..16 {
            get(i << 24, 1 << 24).await;
        }
    }
    let serial = start.elapsed();
    let parallel = Instant::now();
    for i in 0..32 {
        futures_util::future::join_all((0..12).map(|j| get(((i * 12 + j) % 256) << 20, 1 << 20)))
            .await;
    }
    let parallel = parallel.elapsed();
    let tiny = Instant::now();
    for i in 0..512 {
        get(i << 12, 4096).await
    }
    let tiny = tiny.elapsed();
    let drain = Instant::now();
    server.drain().await.unwrap();
    let drain = drain.elapsed();
    if enabled {
        assert!(e.summary(true, None).contains("reliable=true"))
    }
    println!(
        "track={enabled} serial_MiBs={:.1} parallel_MiBs={:.1} tiny_ms={} drain_ms={:.2}",
        1024. / serial.as_secs_f64(),
        384. / parallel.as_secs_f64(),
        tiny.as_millis(),
        drain.as_secs_f64() * 1000.
    );
}

#[test]
fn exact_completion_survives_float_rounding() {
    let total = 1u64 << 60;
    let parse = |n| {
        crate::rpi::Progress::parse(
            &json!({"length_total":total,"transferred_total":n,"progress_percent":100}),
        )
    };
    assert!(parse(total - 1).unwrap().percent < 100.);
    assert_eq!(parse(total).unwrap().percent, 100.);
    assert!(parse(total + 1).is_err());
}

#[tokio::test]
async fn consistent_receiver_aliases_support_fractional_tracking_and_immediate_completion() {
    let complete = json!({"status":"success","error":0,"total":2048,"transferred_bytes":2048,"progress_percent":100.0});
    let tracking = json!({"status":"success","error":0,"length":2048,"transferred":256,"progress_percent":12.5});
    let (immediate, tracked) = tokio::join!(
        attempt(2048, true, vec![complete.clone()]),
        attempt(2048, true, vec![tracking, complete])
    );
    for (r, diag) in [immediate, tracked] {
        assert!(r.advance, "{diag}");
    }
}
