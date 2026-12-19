use super::*;
mod diagnostics;
mod evidence;
mod patch;
mod pause_resume;
mod persistence;
mod queue;
thread_local! {
    pub(crate) static FORBID_QUEUE_IO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
mod read_only;
use crate::server::Server;
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{Seek, SeekFrom, Write},
    net::SocketAddrV4,
    sync::{Arc, Mutex},
    time::Duration,
};
use tempfile::TempDir;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
    time::timeout,
};

const HOST: Ipv4Addr = Ipv4Addr::LOCALHOST;
fn header(size: u64) -> [u8; 0x438] {
    let mut h = [0u8; 0x438];
    h[..4].copy_from_slice(b"\x7fCNT");
    h[0x13] = 1;
    h[0x1a] = 5;
    h[0x40..0x64].copy_from_slice(b"IV0000-TEST00001_00-0123456789ABCDEF");
    h[0x430..].copy_from_slice(&size.to_be_bytes());
    h
}

fn fixture(size: u64) -> (TempDir, Package) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("example.PKG");
    let mut f = File::create(&path).unwrap();
    #[cfg(windows)]
    if size > u32::MAX as u64 {
        drop(f);
        assert!(
            std::process::Command::new("fsutil.exe")
                .args(["sparse", "setflag"])
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        f = File::options().write(true).open(&path).unwrap();
    }
    f.write_all(&header(size)).unwrap();
    f.seek(SeekFrom::Start(size - 4)).unwrap();
    f.write_all(b"tail").unwrap();
    drop(f);
    (dir, Package::open(&path).unwrap())
}

#[test]
fn bad_files() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.pkg");
    for mut data in [vec![], vec![0; 2048], header(2049).to_vec()] {
        data.resize(2048, 0);
        std::fs::write(&p, &data).unwrap();
        assert!(matches!(Package::open(&p), Err(Fault::Header)));
    }
    for i in [0, 0x10, 0x18, 0x40, 0x430] {
        let mut h = header(2048).to_vec();
        h.resize(2048, 0);
        h[i] = 255;
        std::fs::write(&p, h).unwrap();
        assert!(matches!(Package::open(&p), Err(Fault::Header)));
    }
    assert!(Package::open(&p.with_extension("txt")).is_err());
}

#[cfg(windows)]
#[test]
fn reject_special_windows_paths_before_opening() {
    for path in [
        r"\\.\test.pkg",
        r"\\?\GLOBALROOT\test.pkg",
        r"C:\sample:stream.pkg",
        r"\\host\pipe\example.pkg",
        r"\\host@SSL\DavWWWRoot\sample.pkg",
    ] {
        assert!(matches!(
            Package::open(std::path::Path::new(path)),
            Err(Fault::FileType)
        ));
    }
}

#[test]
fn remembered_target_is_rechecked_against_changed_subnet() {
    let mut nic = Adapter {
        name: String::new(),
        ip: "192.168.2.4".parse().unwrap(),
        mask: "255.255.255.0".parse().unwrap(),
    };
    let target = "192.168.2.132".parse().unwrap();
    assert!(nic.allows(target));
    nic.mask = "255.255.255.128".parse().unwrap();
    assert!(!nic.allows(target));
    nic.ip = "192.168.3.4".parse().unwrap();
    assert!(!nic.allows(target));
}

#[test]
fn only_hosts_on_selected_private_network() {
    let a = Adapter {
        name: String::new(),
        ip: "192.168.2.4".parse().unwrap(),
        mask: "255.255.255.0".parse().unwrap(),
    };
    assert!(a.allows("192.168.2.5".parse().unwrap()));
    for ip in [
        "0.0.0.0",
        "127.0.0.1",
        "169.254.2.1",
        "192.168.2.0",
        "192.168.2.255",
        "192.168.2.4",
        "192.168.3.5",
        "8.8.8.8",
        "224.0.0.1",
    ] {
        assert!(!a.allows(ip.parse().unwrap()))
    }
    assert!("example.org".parse::<Ipv4Addr>().is_err());
    assert!(Receiver::new(HOST, HOST, 12801, Profile::Rawblue).is_err());
}

#[test]
fn legacy_and_modern_reports() {
    let v = rpi::decode(
        br#"{"length_total":0x200000000,"transferred_total":0x100000000,"name":"0xa"}"#,
    )
    .unwrap();
    assert_eq!(v["name"], "0xa");
    assert_eq!(rpi::Progress::parse(&v).unwrap().percent, 50.);
    assert!(rpi::Progress::parse(&json!({"progress_percent":101})).is_err());
    assert!(rpi::Progress::parse(&json!({"progress_percent":100,"error":-8})).is_err());
    assert!(rpi::decode(b"broken").is_err());
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(4))
        .build()
        .unwrap()
}
#[tokio::test]
async fn sparse_large_file_and_ranges() {
    let size = (1u64 << 32) + 16384;
    let (_dir, pkg) = fixture(size);
    let s = Server::start(HOST, HOST, pkg).await.unwrap();
    let url = &s.url;
    let c = client();
    let head = c
        .head(url)
        .header("Range", "bytes=1-2")
        .send()
        .await
        .unwrap();
    assert_eq!(head.status(), 200);
    assert_eq!(head.headers()["Content-Length"], size.to_string());
    assert!(head.bytes().await.unwrap().is_empty());
    assert_eq!(s.bytes(), 0);
    for range in [
        "bytes=-4".into(),
        format!("bytes={}-", size - 4),
        format!("bytes={}-{}", size - 4, size + 10),
    ] {
        let r = c.get(url).header("range", range).send().await.unwrap();
        assert_eq!(r.status(), 206);
        assert_eq!(
            r.headers()["Content-Range"],
            format!("bytes {}-{}/{}", size - 4, size - 1, size)
        );
        assert_eq!(r.bytes().await.unwrap(), "tail");
    }
    for range in [
        "bytes=-",
        "bytes=0-1,4-6",
        "bytes=+1-2",
        "bytes=9-2",
        "bytes=-0",
        "items=1-2",
        "bytes=0-abc",
        "bytes=18446744073709551616-",
        "bytes=9999999999-",
    ] {
        let r = c.get(url).header("Range", range).send().await.unwrap();
        assert_eq!(r.status(), 416);
        assert_eq!(r.headers()["Content-Range"], format!("bytes */{size}"));
    }
    assert_eq!(s.bytes(), 12);
}

async fn raw(url: &str, path: &str) -> String {
    let addr = url[7..].split('/').next().unwrap();
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream
        .write_all(format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut msg = String::new();
    stream.read_to_string(&mut msg).await.unwrap();
    msg
}

#[tokio::test]
async fn peer_token_traversal_restart() {
    let (_dir, pkg) = fixture(2048);
    let deny = Server::start(HOST, Ipv4Addr::new(127, 0, 0, 2), pkg.clone())
        .await
        .unwrap();
    assert!(client().get(&deny.url).send().await.is_err());
    assert!(
        client()
            .get(format!("{}?extra=1", deny.url))
            .send()
            .await
            .is_err()
    );
    let s = Server::start(HOST, HOST, pkg.clone()).await.unwrap();
    let token = s.url.split('/').next_back().unwrap().to_owned();
    for path in [
        "/",
        "/wrong.pkg",
        "/../a.pkg",
        "/%2e%2e%2fa.pkg",
        &format!("/wrong.pkg?file={token}"),
        &format!("/{token}/extra?file=bad"),
        &format!("/%2e%2e%2f{token}?x=1"),
        &format!("http://example.invalid/{token}?x=1"),
        &format!("/../{token}"),
    ] {
        assert!(raw(&s.url, path).await.starts_with("HTTP/1.1 404"));
    }
    assert_eq!(client().post(&s.url).send().await.unwrap().status(), 405);
    drop(s);
    tokio::task::yield_now().await;
    let next = Server::start(HOST, HOST, pkg).await.unwrap();
    assert!(
        raw(&next.url, &format!("/{token}"))
            .await
            .starts_with("HTTP/1.1 404")
    );
}

#[tokio::test]
async fn exact_package_path_allows_console_query_for_head_get_and_range() {
    let (_dir, pkg) = fixture(2048);
    let server = Server::start(HOST, HOST, pkg).await.unwrap();
    let url = format!("{}?download=1&file=..%2Fother.pkg", server.url);
    let c = client();
    let head = c.head(&url).send().await.unwrap();
    assert_eq!(head.status(), 200);
    assert_eq!(head.headers()["content-length"], "2048");
    assert!(head.bytes().await.unwrap().is_empty());
    let response = c
        .get(&url)
        .header("Range", "bytes=2044-")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 206);
    assert_eq!(response.headers()["content-range"], "bytes 2044-2047/2048");
    assert_eq!(response.bytes().await.unwrap(), "tail");
    let full = c.get(&url).send().await.unwrap();
    assert_eq!(full.status(), 200);
    assert_eq!(full.bytes().await.unwrap().len(), 2048);
    assert_eq!(
        c.get(&url)
            .header("Range", "bytes=2048-")
            .send()
            .await
            .unwrap()
            .status(),
        416
    );
    assert_eq!(c.post(&url).send().await.unwrap().status(), 405);
    assert_eq!(server.bytes(), 2052);
    assert_eq!(server.requests_with_query(), 5);
    assert_eq!(server.not_found(), 0);
}

#[tokio::test]
async fn reconnect_and_parallel_reads() {
    let (_dir, pkg) = fixture(16 * 1024 * 1024);
    let s = Server::start(HOST, HOST, pkg).await.unwrap();
    let mut r = client().get(&s.url).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.chunk().await.unwrap().is_some());
    drop(r);
    let requests = (0..8).map(|i| {
        let s = &s;
        async move {
            let start = i % 2 == 0;
            let range = if start { "bytes=0-3" } else { "bytes=-4" };
            let r = client()
                .get(&s.url)
                .header("Range", range)
                .send()
                .await
                .unwrap();
            assert_eq!(
                r.bytes().await.unwrap().as_ref(),
                if start { b"\x7fCNT" } else { b"tail" }
            );
        }
    });
    futures_util::future::join_all(requests).await;
}

#[derive(Default)]
struct Mock {
    calls: Vec<String>,
    url: String,
    stop: bool,
    lost_reply: bool,
    polls: usize,
}

async fn handle(
    State(shared): State<Arc<Mutex<Mock>>>,
    Path(op): Path<String>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let mut m = shared.lock().unwrap();
    m.calls.push(op.clone());
    Json(match op.as_str() {
        "is_exists" => json!({"status":"success","exists":"false"}),
        "install" => {
            assert_eq!(body["type"], "direct");
            m.url = body["packages"][0].as_str().unwrap().to_owned();
            assert!(m.url.starts_with("http://127.0.0.1:"));
            if m.lost_reply {
                json!({})
            } else {
                json!({"status":"success","task_id":7})
            }
        }
        "get_task_progress" => {
            assert_eq!(body["task_id"], 7);
            m.polls += 1;
            if m.polls == 1 {
                json!({"status":"fail"})
            } else {
                json!({"status":"success","error":0,"length_total":2048,"transferred_total":2048,"progress_percent":100})
            }
        }
        "stop_task" => {
            assert_eq!(body["task_id"], 7);
            m.stop = true;
            json!({"status":"success"})
        }
        _ => unreachable!(),
    })
}

async fn mock() -> (Receiver, Arc<Mutex<Mock>>) {
    let listener = TcpListener::bind((HOST, 0)).await.unwrap();
    let remote = SocketAddrV4::new(HOST, listener.local_addr().unwrap().port());
    let state = Arc::new(Mutex::new(Mock::default()));
    let app = Router::new()
        .route(
            "/api/status",
            get(|| async { Json(json!({"version":"3.58"})) }),
        )
        .route("/api/{op}", post(handle))
        .with_state(state.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (
        Receiver::build(HOST, remote, Profile::Rawblue, Duration::from_secs(2)).unwrap(),
        state,
    )
}

#[tokio::test]
async fn invalidation_before_the_first_install_poll_never_submits() {
    for (profile, cancel_before_probe) in [
        (Profile::Classic, true),
        (Profile::Classic, false),
        (Profile::Rawblue, true),
        (Profile::Rawblue, false),
    ] {
        let (endpoint, requests) = mock().await;
        let receiver =
            Receiver::build(HOST, endpoint.remote, profile, Duration::from_secs(2)).unwrap();
        let (_dir, package) = fixture(2048);
        let (tx, rx) = oneshot::channel();
        let mut tx = Some(tx);
        if cancel_before_probe {
            tx.take().unwrap().send(()).unwrap();
        }
        let mut terminal = None;
        run(receiver, package, rx, |report| {
            if report.stage == Stage::Submitting
                && let Some(tx) = tx.take()
            {
                // Same synchronous invalidation used by desktop execution::transfer.
                tx.send(()).unwrap();
            }
            terminal = Some(report);
        })
        .await;
        assert_eq!(terminal.unwrap().stage, Stage::Stopped);
        let calls = &requests.lock().unwrap().calls;
        assert!(!calls.iter().any(|op| op == "install" || op == "stop_task"));
        if !cancel_before_probe {
            assert_eq!(calls, &["is_exists"]);
            assert!(tx.is_none());
        }
    }
}

#[tokio::test]
async fn mock_install_recovers_without_resubmitting() {
    let (r, m) = mock().await;
    assert_eq!(r.probe().await.unwrap().version.as_deref(), Some("3.58"));
    let (_dir, pkg) = fixture(2048);
    let (_tx, rx) = oneshot::channel();
    let (send, mut reports) = tokio::sync::mpsc::unbounded_channel();
    let job = tokio::spawn(run(r, pkg, rx, move |event| send.send(event).unwrap()));
    let mut retry = false;
    let mut complete = false;
    while let Some(event) = timeout(Duration::from_secs(6), reports.recv())
        .await
        .unwrap()
    {
        match event.stage {
            Stage::Waiting => {
                let url = m.lock().unwrap().url.clone();
                assert_eq!(
                    client()
                        .get(url)
                        .send()
                        .await
                        .unwrap()
                        .bytes()
                        .await
                        .unwrap()
                        .len(),
                    2048
                );
            }
            Stage::Reconnecting => {
                retry = true;
                assert!(event.progress.is_none())
            }
            Stage::ReportedComplete => {
                complete = true;
                assert_eq!(event.served, 2048);
                assert_eq!(event.progress.unwrap().percent, 100.);
            }
            _ => {}
        }
    }
    job.await.unwrap();
    assert!(retry && complete);
    assert_eq!(
        m.lock()
            .unwrap()
            .calls
            .iter()
            .filter(|x| *x == "install")
            .count(),
        1
    );
}

#[tokio::test]
async fn cancellation_revokes_url_and_stops_task() {
    let (r, m) = mock().await;
    let (_dir, pkg) = fixture(2048);
    let (tx, rx) = oneshot::channel();
    let mut cancel = Some(tx);
    let mut last = None;
    timeout(
        Duration::from_secs(5),
        run(r, pkg, rx, |e| {
            if e.stage == Stage::Waiting {
                cancel.take().unwrap().send(()).unwrap()
            }
            last = e.fault;
        }),
    )
    .await
    .unwrap();
    assert_eq!(last, Some(Fault::Cancelled));
    let url = m.lock().unwrap().url.clone();
    assert!(m.lock().unwrap().stop);
    assert!(client().get(url).send().await.is_err());
}

#[tokio::test]
async fn ambiguous_install_fails_closed() {
    let (r, m) = mock().await;
    m.lock().unwrap().lost_reply = true;
    let (_dir, pkg) = fixture(2048);
    let (_tx, rx) = oneshot::channel();
    let mut last = None;
    run(r, pkg, rx, |e| last = e.fault).await;
    assert_eq!(last, Some(Fault::UnknownSubmission));
    assert_eq!(m.lock().unwrap().calls, ["is_exists", "install"]);
}

#[tokio::test]
async fn silent_receiver_times_out() {
    let l = TcpListener::bind((HOST, 0)).await.unwrap();
    let r = Receiver::build(
        HOST,
        SocketAddrV4::new(HOST, l.local_addr().unwrap().port()),
        Profile::Classic,
        Duration::from_millis(100),
    )
    .unwrap();
    assert_eq!(r.probe().await.unwrap_err(), Fault::Timeout);
}

async fn probe_server(app: Router, profile: Profile) -> Receiver {
    let listener = TcpListener::bind((HOST, 0)).await.unwrap();
    let addr = SocketAddrV4::new(HOST, listener.local_addr().unwrap().port());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Receiver::build(HOST, addr, profile, Duration::from_secs(2)).unwrap()
}

#[tokio::test]
async fn unknown_version_is_not_inferred_from_port() {
    let api = Router::new().route(
        "/api/is_exists",
        post(|| async { r#"{"status":"success","exists":"true","size":0xAFF}"# }),
    );
    for profile in [Profile::Classic, Profile::Rawblue] {
        let r = probe_server(api.clone(), profile).await;
        let detection = r.probe().await.unwrap();
        assert_eq!(detection.profile, profile);
        assert!(detection.version.is_none());
    }
    let p = rpi::Progress::parse(&json!({"transferred_bytes":128,"total":512,
        "progress_percent":25,"rest_sec":14}))
    .unwrap();
    assert_eq!((p.percent, p.eta), (25., Some(14)));
}

#[tokio::test]
async fn refuses_redirects_and_unbounded_or_unrelated_replies() {
    use axum::response::Redirect;
    let success = r#"{"status":"success","exists":true}"#;
    let redirect = Router::new()
        .route(
            "/api/is_exists",
            post(|| async { Redirect::temporary("/other") }),
        )
        .route("/other", post(move || async move { success }));
    let oversized = Router::new().route(
        "/api/is_exists",
        post(move || async move { " ".repeat(32768) + success }),
    );
    let unrelated = Router::new().route(
        "/api/is_exists",
        post(|| async { r#"{"status":"success"}"# }),
    );
    for api in [redirect, oversized, unrelated] {
        let receiver = probe_server(api, Profile::Classic).await;
        assert_eq!(receiver.probe().await.unwrap_err(), Fault::Protocol);
    }
}

#[tokio::test]
async fn repeated_ranges_and_conditional_requests() {
    let (_dir, pkg) = fixture(2048);
    let s = Server::start(HOST, HOST, pkg).await.unwrap();
    let duplicate = client()
        .get(&s.url)
        .header("Range", "bytes=1-2")
        .header("Range", "bytes=-4")
        .send()
        .await
        .unwrap();
    assert_eq!(duplicate.status(), 416);
    let fallback = client()
        .get(&s.url)
        .header("Range", "bytes=1-2")
        .header("If-Range", "\"stale\"")
        .send()
        .await
        .unwrap();
    assert_eq!(fallback.status(), 200);
    assert_eq!(fallback.bytes().await.unwrap().len(), 2048);
}

#[tokio::test]
async fn pending_submission_streams_but_does_not_imply_completion() {
    let app = Router::new()
        .route("/api/is_exists", post(|| async { json_reply() }))
        .route(
            "/api/install",
            post(|Json(body): Json<Value>| async move {
                let url = body["packages"][0].as_str().unwrap();
                assert_eq!(
                    client()
                        .get(url)
                        .send()
                        .await
                        .unwrap()
                        .bytes()
                        .await
                        .unwrap()
                        .len(),
                    2048
                );
                tokio::time::sleep(Duration::from_secs(5)).await;
                Json(json!({"status":"success","task_id":1}))
            }),
        );
    fn json_reply() -> Json<Value> {
        Json(json!({"status":"success","exists":false}))
    }
    let receiver = probe_server(app, Profile::Classic).await;
    let (_dir, pkg) = fixture(2048);
    let (tx, rx) = oneshot::channel();
    let mut cancel = Some(tx);
    let mut last = None;
    timeout(
        Duration::from_secs(3),
        run(receiver, pkg, rx, |e| {
            if e.stage == Stage::Submitting && e.served == 2048 {
                assert!(e.rate > 0 && e.progress.is_none());
                cancel.take().unwrap().send(()).unwrap();
            }
            last = e.fault;
        }),
    )
    .await
    .unwrap();
    assert_eq!(last, Some(Fault::CancelUnconfirmed));
}

// flatz server.c emits unquoted hexadecimal words and byte counts.
fn progress_wire(profile: Profile, mut v: Value) -> String {
    if profile == Profile::Rawblue || v.get("length_total").is_none() {
        return v.to_string();
    }
    let obj = v.as_object_mut().unwrap();
    for name in ["total", "transferred_bytes", "progress_percent"] {
        obj.remove(name);
    }
    if obj["length_total"] == 0 {
        obj.insert("rest_sec".into(), json!(u32::MAX));
        obj.insert("rest_sec_total".into(), json!(u32::MAX));
    }
    for name in [
        "length",
        "transferred",
        "length_total",
        "transferred_total",
        "bits",
    ] {
        obj.insert(
            name.into(),
            json!(format!("0x{:X}", obj[name].as_u64().unwrap())),
        );
    }
    let mut wire = v.to_string();
    for value in v
        .as_object()
        .unwrap()
        .values()
        .filter(|v| v.as_str().is_some_and(|s| s.starts_with("0x")))
    {
        wire = wire.replace(&value.to_string(), value.as_str().unwrap());
    }
    wire
}
