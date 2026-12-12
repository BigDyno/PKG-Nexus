use super::*;
use crate::rpi::Progress;
use axum::http::StatusCode;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn task_error_preserves_all_32_bits() {
    let fault = Fault::ConsoleError(RpiCode(0x80991404));
    for value in [
        json!(-2137451516i64),
        json!(2157515780u64),
        json!("  -2137451516 "),
        json!("2157515780"),
        json!("0X80991404"),
        json!(" 0x80991404 "),
        json!("Task failed (0X80991404)"),
        json!(2157515780.0),
    ] {
        let response = json!({"error":value,"progress_percent":100});
        assert_eq!(Progress::parse(&response).unwrap_err(), fault);
    }
    for raw in [
        br#"{"error":0X80991404}"#.as_slice(),
        br#"{"error_code":-2137451516,"error_code_hex":"0x80991404"}"#,
        br#"{"error":0,"error_code_hex":"80991404"}"#,
        br#"{"error":"message","error_code":0x80991404}"#,
    ] {
        assert_eq!(
            Progress::parse(&rpi::decode(raw).unwrap()).unwrap_err(),
            fault
        );
    }
    assert_eq!(
        serde_json::to_value(fault).unwrap(),
        json!({"ConsoleError":2157515780u64})
    );
    assert_eq!(
        format!("{fault:?}"),
        "ConsoleError(0x80991404 signed=-2137451516 unsigned=2157515780)"
    );
    for (input, expected) in [
        (json!("-0x1"), u32::MAX),
        (json!(-2147483648i64), 0x80000000),
        (json!("0xffffffff"), u32::MAX),
        (json!(1), 1),
    ] {
        assert_eq!(
            Progress::parse(&json!({"error":input})).unwrap_err(),
            Fault::ConsoleError(RpiCode(expected))
        );
    }
}

#[test]
fn no_error_variants_and_large_progress_counters() {
    for zero in [
        json!(0),
        json!(0.0),
        json!("0"),
        json!("-0"),
        json!(" 0X00000000 "),
        json!(null),
        json!(" "),
    ] {
        let p = Progress::parse(&json!({"status":"success","error":zero,"bits":394,
            "length_total":9316925440u64,"transferred_total":3772186624u64,
            "progress_percent":40,"rest_sec_total":83}))
        .unwrap();
        assert!((40.0..41.0).contains(&p.percent));
        assert_eq!(p.received, Some(3772186624));
        assert_eq!(p.eta, Some(83));
    }
    let p=Progress::parse(&json!({"error":0,"length_total":9316925440u64,"transferred_total":9316925440u64,"rest_sec_total":0})).unwrap();
    assert_eq!(p.percent, 100.0);
}

#[test]
fn malformed_fields_never_masquerade_as_task_errors_or_completion() {
    for bad in [
        json!(true),
        json!([]),
        json!({}),
        json!("unexpected"),
        json!(1.5),
        json!("--1"),
        json!("0x"),
        json!("0x100000000"),
        json!(-2147483649i64),
        json!(4294967296u64),
    ] {
        assert_eq!(
            Progress::parse(&json!({"error":bad,"progress_percent":100})).unwrap_err(),
            Fault::Protocol
        );
    }
    assert_eq!(
        Progress::parse(&json!({"error_code":1,"error_code_hex":"0x02","progress_percent":100}))
            .unwrap_err(),
        Fault::Protocol
    );
    assert_eq!(
        rpi::decode(br#"{"error":10x12}"#).unwrap_err(),
        Fault::Protocol
    );
}

fn capture(receiver: Receiver) -> (Receiver, Arc<Mutex<Vec<String>>>) {
    let records = Arc::new(Mutex::new(Vec::new()));
    let sink = records.clone();
    (
        receiver.with_diagnostics(move |line| sink.lock().unwrap().push(line)),
        records,
    )
}
fn lookup() -> Router {
    Router::new().route(
        "/api/is_exists",
        post(|| async { Json(json!({"status":"success","exists":false})) }),
    )
}
async fn run_once(receiver: Receiver) -> Report {
    let (_dir, pkg) = fixture(2048);
    let (_tx, rx) = oneshot::channel();
    let mut last = Report::default();
    timeout(
        Duration::from_secs(6),
        run(receiver, pkg, rx, |event| last = event),
    )
    .await
    .unwrap();
    last
}

#[tokio::test]
async fn failed_lookup_is_not_a_task_error() {
    let app=Router::new().route("/api/get_task_progress",post(||async{
        (StatusCode::NOT_FOUND,Json(json!({"status":"fail","error_code":-2137456615i64,"error_code_hex":"0x80990019"})))
    }));
    let (r, lines) = capture(probe_server(app, Profile::Rawblue).await);
    assert_eq!(
        r.progress(5, false).await.unwrap_err(),
        Fault::RejectedCode(RpiCode(0x80990019))
    );
    let text = lines.lock().unwrap().join("\n");
    assert!(text.contains("http=404") && text.contains("0x80990019") && text.contains("task_id=5"));
}

#[tokio::test]
async fn rejected_install_records_code_without_echoing_receiver_text() {
    let app=lookup().route("/api/install",post(||async{
        Json(json!({"status":"fail","error":"private-url\nmalicious","error_code":"-2137456619","title":"private-title"}))
    }));
    let (r, lines) = capture(probe_server(app, Profile::Classic).await);
    let last = run_once(r).await;
    assert_eq!(last.fault, Some(Fault::RejectedCode(RpiCode(0x80990015))));
    assert_eq!(last.connections, Some(0));
    assert_eq!(last.task_id, None);
    let text = lines.lock().unwrap().join("\n");
    assert!(text.contains("op=install http=200") && text.contains("0x80990015"));
    assert!(!text.contains("private") && !text.contains("malicious"));
}

#[tokio::test]
async fn duplicate_task_after_successful_metadata_reads_is_not_a_package_404() {
    let app = lookup().route(
        "/api/install",
        post(|Json(body): Json<Value>| async move {
            let url = body["packages"][0].as_str().unwrap();
            let c = client();
            let first = c.get(url).send().await.unwrap();
            assert_eq!(first.status(), 200);
            assert_eq!(first.bytes().await.unwrap().len(), 524288);
            for (range, size) in [("bytes=10880-12191", 1312), ("bytes=429744-431443", 1700)] {
                let part = c.get(url).header("Range", range).send().await.unwrap();
                assert_eq!(part.status(), 206);
                assert_eq!(part.bytes().await.unwrap().len(), size);
            }
            Json(json!({"status":"fail","error_code":-2137456619i64,"error_code_hex":"0x80990015"}))
        }),
    );
    let (receiver, lines) = capture(probe_server(app, Profile::Rawblue).await);
    let (_dir, pkg) = fixture(524288);
    let (_tx, rx) = oneshot::channel();
    let mut last = Report::default();
    timeout(
        Duration::from_secs(6),
        run(receiver, pkg, rx, |report| last = report),
    )
    .await
    .unwrap();
    assert_eq!(last.fault, Some(Fault::RejectedCode(RpiCode(0x80990015))));
    assert_eq!(last.task_id, None);
    assert_eq!(
        (last.connections, last.requests, last.served),
        (Some(3), 3, 527300)
    );
    assert_eq!((last.requests_with_query, last.not_found), (0, 0));
    let text = lines.lock().unwrap().join("\n");
    assert_eq!(text.matches("op=install ").count(), 1);
    assert!(!text.contains("op=get_task_progress") && !text.contains("op=stop_task"));
}

#[tokio::test]
async fn console_error_after_first_poll_without_callback() {
    let polls = Arc::new(AtomicUsize::new(0));
    let app = lookup()
        .route(
            "/api/install",
            post(|| async { Json(json!({"status":"success","task_id":"42"})) }),
        )
        .route(
            "/api/get_task_progress",
            post(move || {
                let poll = polls.fetch_add(1, Ordering::Relaxed);
                async move {
                    Json(if poll == 0 {
                        json!({"status":"success","error":"0x0","progress_percent":1})
                    } else {
                        json!({"status":"success","error":-2137451516i64,"progress_percent":100})
                    })
                }
            }),
        );
    let (r, lines) = capture(probe_server(app, Profile::Rawblue).await);
    let last = run_once(r).await;
    assert_eq!(last.stage, Stage::Failed);
    assert_eq!(last.fault, Some(Fault::ConsoleError(RpiCode(0x80991404))));
    assert_eq!(last.progress.unwrap().percent, 1.);
    assert_eq!(
        (last.task_id, last.connections, last.requests, last.served),
        (Some(42), Some(0), 0, 0)
    );
    let text = lines.lock().unwrap().join("\n");
    assert!(text.contains("install accepted task_id=42") && text.contains("percent: 1.0"));
    assert!(text.contains("signed=-2137451516") && text.contains("connections=0"));
    assert_eq!(text.matches("op=install ").count(), 1);
}

#[tokio::test]
async fn mock_download_with_appended_query_completes_after_one_submission() {
    let app = lookup()
        .route("/api/install",post(|Json(body):Json<Value>|async move{
            let url=body["packages"][0].as_str().unwrap();
            assert!(!url.contains('?'));
            let c=client();
            assert_eq!(c.head(url).send().await.unwrap().status(),200);
            let data=c.get(format!("{url}?private-tag=1")).header("Range","bytes=0-").send().await.unwrap();
            assert_eq!(data.status(),206);
            let bytes=data.bytes().await.unwrap();
            assert_eq!(bytes.len(),2048);
            assert_eq!(&bytes[..4],b"\x7fCNT");
            assert_eq!(&bytes[2044..],b"tail");
            Json(json!({"status":"success","task_id":12}))
        }))
        .route("/api/get_task_progress",post(||async{
            Json(json!({"status":"success","error":0,"transferred_total":2048,"length_total":2048}))
        }));
    let (receiver, lines) = capture(probe_server(app, Profile::Rawblue).await);
    let result = run_once(receiver).await;
    assert_eq!(result.stage, Stage::ReportedComplete);
    assert_eq!(result.served, 2048);
    assert_eq!(
        (
            result.requests,
            result.requests_with_query,
            result.not_found
        ),
        (2, 1, 0)
    );
    let text = lines.lock().unwrap().join("\n");
    assert_eq!(text.matches("op=install ").count(), 1);
    assert!(text.contains("path_match=true query_present=true http=206"));
    assert!(!text.contains("private-tag"));
}

#[tokio::test]
async fn callback_records_ranges_status_bytes_and_redacts_sensitive_input() {
    let app = lookup()
        .route(
            "/api/install",
            post(|Json(body): Json<Value>| async move {
                let url = body["packages"][0].as_str().unwrap();
                let c = client();
                assert_eq!(c.head(url).send().await.unwrap().status(), 200);
                let r = c
                    .get(url)
                    .header("Range", "bytes=0-3")
                    .send()
                    .await
                    .unwrap();
                assert_eq!(r.status(), 206);
                assert_eq!(r.bytes().await.unwrap().len(), 4);
                assert_eq!(
                    c.get(url)
                        .header("Range", "private-range")
                        .send()
                        .await
                        .unwrap()
                        .status(),
                    416
                );
                assert_eq!(
                    c.head(format!("{url}?private-query"))
                        .send()
                        .await
                        .unwrap()
                        .status(),
                    200
                );
                assert_eq!(
                    c.get(format!("{url}/bad?private-query"))
                        .send()
                        .await
                        .unwrap()
                        .status(),
                    404
                );
                assert_eq!(c.post(url).send().await.unwrap().status(), 405);
                Json(json!({"status":"success","task_id":9,"title":url}))
            }),
        )
        .route(
            "/api/get_task_progress",
            post(|| async { Json(json!({"status":"success","error":"0x80991404"})) }),
        );
    let (r, lines) = capture(probe_server(app, Profile::Classic).await);
    let last = run_once(r).await;
    assert_eq!(
        (last.connections, last.requests, last.served),
        (Some(6), 6, 4)
    );
    assert_eq!((last.requests_with_query, last.not_found), (2, 1));
    let text = lines.lock().unwrap().join("\n");
    for pattern in [
        "method=HEAD",
        "method=GET range=bytes=0-3",
        "http=206",
        "bytes_served=4",
        "range=invalid",
        "http=416",
        "path_match=true query_present=true http=200",
        "path_match=false query_present=true http=404",
        "method=POST",
        "http=405",
    ] {
        assert!(text.contains(pattern), "{pattern} missing from {text}");
    }
    for secret in [
        "127.0.0.1",
        "private-",
        ".pkg",
        "example.PKG",
        "http://",
        "<workspace>",
    ] {
        assert!(!text.contains(secret));
    }
}

#[tokio::test]
async fn malformed_poll_retries_only_progress() {
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let polls = Arc::new(AtomicUsize::new(0));
    let app=lookup().route("/api/install",post(move||{
        count.fetch_add(1,Ordering::Relaxed);
        async{Json(json!({"status":"success","task_id":123}))}
    })).route("/api/get_task_progress",post(move||{
        let i=polls.fetch_add(1,Ordering::Relaxed);
        async move{Json(json!({"status":"success","progress_percent":100,"error":if i==0{"bad-field"}else{"0"}}))}
    }));
    let r = probe_server(app, Profile::Classic).await;
    let (_dir, pkg) = fixture(2048);
    let (_tx, rx) = oneshot::channel();
    let mut events = Vec::new();
    timeout(Duration::from_secs(6), run(r, pkg, rx, |e| events.push(e)))
        .await
        .unwrap();
    assert!(
        events
            .iter()
            .any(|e| e.stage == Stage::Reconnecting && e.fault == Some(Fault::Protocol))
    );
    assert_eq!(events.last().unwrap().stage, Stage::ReportedComplete);
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn rejected_stop_retains_code_without_claiming_remote_cancellation() {
    let app = lookup()
        .route(
            "/api/install",
            post(|| async { Json(json!({"status":"success","task_id":3})) }),
        )
        .route(
            "/api/stop_task",
            post(|| async { Json(json!({"status":"fail","error_code_hex":"0x80990019"})) }),
        );
    let receiver = probe_server(app, Profile::Classic).await;
    assert!(!receiver.trace.enabled());
    let (_dir, pkg) = fixture(2048);
    let (tx, rx) = oneshot::channel();
    let mut cancel = Some(tx);
    let mut last = Report::default();
    run(receiver, pkg, rx, |report| {
        if report.stage == Stage::Waiting {
            cancel.take().unwrap().send(()).unwrap()
        }
        last = report;
    })
    .await;
    assert_eq!(last.stage, Stage::Stopped);
    assert_eq!(last.fault, Some(Fault::CancelRejected(RpiCode(0x80990019))));
}

#[tokio::test]
async fn tcp_only_and_wrong_peer_do_not_count_as_package_requests() {
    let (_dir, pkg) = fixture(2048);
    for (peer, connections) in [(HOST, 1), (Ipv4Addr::new(127, 0, 0, 2), 0)] {
        let server = Server::start(HOST, peer, pkg.clone()).await.unwrap();
        let address = server.url[7..].split('/').next().unwrap();
        let mut stream = TcpStream::connect(address).await.unwrap();
        stream.shutdown().await.unwrap();
        let _ = timeout(Duration::from_secs(2), stream.read_u8())
            .await
            .unwrap();
        assert_eq!(server.connections(), connections);
        assert_eq!(server.requests(), 0);
        assert_eq!(server.bytes(), 0);
    }
}

#[tokio::test]
async fn ambiguous_non_json_install_is_never_replayed() {
    let app = lookup().route(
        "/api/install",
        post(|| async { (StatusCode::BAD_GATEWAY, "private-body") }),
    );
    let (r, lines) = capture(probe_server(app, Profile::Classic).await);
    assert_eq!(run_once(r).await.fault, Some(Fault::UnknownSubmission));
    let text = lines.lock().unwrap().join("\n");
    assert_eq!(text.matches("op=install ").count(), 1);
    assert!(
        text.contains("http=502")
            && text.contains("UnknownSubmission")
            && !text.contains("private-body")
    );
}
