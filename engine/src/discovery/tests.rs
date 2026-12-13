use super::*;
use crate::Support;
use axum::{
    Json, Router,
    routing::{get, post},
};
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    time::timeout,
};
const LOCAL: Ipv4Addr = Ipv4Addr::LOCALHOST;

fn adapter(ip: [u8; 4], mask: [u8; 4]) -> Adapter {
    Adapter {
        name: String::new(),
        ip: ip.into(),
        mask: mask.into(),
    }
}

#[test]
fn only_private_neighbors_and_fixed_ports() {
    let mut a = adapter([192, 168, 5, 132], [255, 255, 255, 248]);
    let b = adapter([192, 168, 5, 133], [255, 255, 255, 248]);
    let mut stats = Stats::default();
    let peers = targets(a.ip, &[a.clone(), b], &mut stats).unwrap();
    assert_eq!(peers.len(), 8);
    assert_eq!(stats.excluded, 4);
    for p in peers {
        assert!(matches!(p.port(), 12800 | 12801));
        assert!(matches!(
            p.ip().octets(),
            [192, 168, 5, 129 | 130 | 131 | 134]
        ));
    }
    a.mask = Ipv4Addr::new(255, 255, 255, 0);
    assert_eq!(targets(a.ip, &[a.clone()], &mut stats).unwrap().len(), 506);
    for mask in [[255, 255, 254, 0], [255, 255, 0, 0], [255, 0, 0, 0]] {
        a.mask = mask.into();
        assert_eq!(
            targets(a.ip, &[a.clone()], &mut stats),
            Err(Fault::SubnetTooLarge)
        );
    }
    a.mask = Ipv4Addr::new(255, 0, 255, 0);
    assert_eq!(
        targets(a.ip, &[a.clone()], &mut stats),
        Err(Fault::Interface)
    );
    assert_eq!(targets(LOCAL, &[a], &mut stats), Err(Fault::Interface));
    let public = adapter([8, 8, 8, 8], [255, 255, 255, 0]);
    assert_eq!(
        targets(public.ip, &[public], &mut stats),
        Err(Fault::Interface)
    );
}

async fn listener() -> (TcpListener, SocketAddrV4) {
    let l = TcpListener::bind((LOCAL, 0)).await.unwrap();
    let addr = SocketAddrV4::new(LOCAL, l.local_addr().unwrap().port());
    (l, addr)
}

async fn mock(kind: &'static str) -> SocketAddrV4 {
    let (l, addr) = listener().await;
    let mut app = Router::new().route(
        "/api/is_exists",
        post(move |Json(body): Json<serde_json::Value>| async move {
            assert_eq!(body, json!({"title_id":"CUSA00001"}));
            if kind == "foreign" {
                json!({"status":"success"}).to_string()
            } else {
                json!({"status":"success","exists":false,"size":"unavailable"}).to_string()
            }
        }),
    );
    if kind != "classic" {
        app = app.route(
            "/api/status",
            get(move || async move {
                let mut v = json!({
                    "status": "success",
                    "service": "PS4 Remote Package Installer",
                    "version": "3.58",
                    "author": "Ari",
                    "port": addr.port()
                });
                match kind {
                    "wrong" => v["port"] = json!(0),
                    "malformed" => v["version"] = json!(3.58),
                    "long" => v["author"] = json!("x".repeat(65)),
                    "foreign_service" => v["service"] = json!("printer"),
                    "error" => v["error"] = json!(42),
                    _ => {}
                }
                Json(v)
            }),
        );
    }
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    addr
}

#[tokio::test]
async fn multiple_validated_profiles_and_progress() {
    let raw = mock("raw").await;
    let classic = mock("classic").await;
    let mut hosts = vec![raw, classic];
    for kind in [
        "foreign",
        "wrong",
        "malformed",
        "long",
        "foreign_service",
        "error",
    ] {
        hosts.push(mock(kind).await);
    }
    let (_tx, rx) = oneshot::channel();
    let mut steps = vec![];
    let mut stats = Stats::default();
    let found = search(LOCAL, hosts, rx, |n, t| steps.push((n, t)), &mut stats)
        .await
        .unwrap();
    assert_eq!(steps, (0..=8).map(|n| (n, 8)).collect::<Vec<_>>());
    assert_eq!(found.len(), 2);
    assert_eq!(
        (
            stats.endpoints,
            stats.tcp_ok,
            stats.lookup_failed,
            stats.lookup_ok
        ),
        (8, 8, 1, 7)
    );
    assert_eq!(
        (
            stats.unavailable,
            stats.conflict,
            stats.accepted,
            stats.rawblue
        ),
        (1, 5, 2, 1)
    );
    let a = &found
        .iter()
        .find(|x| x.port == raw.port())
        .unwrap()
        .detection;
    assert_eq!(a.profile, Profile::Rawblue);
    assert_eq!(a.version.as_deref(), Some("3.58"));
    assert_eq!(a.capabilities.receiver_log, Support::Confirmed);
    let b = &found
        .iter()
        .find(|x| x.port == classic.port())
        .unwrap()
        .detection;
    assert_eq!(b.profile, Profile::Classic);
    assert_eq!(b.capabilities.status, Support::Unsupported);
    assert_eq!(b.capabilities.receiver_log, Support::Unverified);
    assert!(b.version.is_none());
}

#[tokio::test]
async fn closed_and_silent_endpoints_expire() {
    let (held, silent) = listener().await;
    let (unused, closed) = listener().await;
    drop(unused);
    let (_tx, rx) = oneshot::channel();
    let mut stats = Stats::default();
    let found = timeout(
        Duration::from_secs(3),
        search(LOCAL, vec![silent, closed], rx, |_, _| {}, &mut stats),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(found.is_empty());
    assert_eq!(
        (stats.tcp_ok, stats.tcp_failed, stats.lookup_timeout),
        (1, 1, 1),
        "{}",
        stats.summary(None)
    );
    drop(held);
}

#[tokio::test]
async fn bounded_in_flight_and_prompt_cancellation() {
    let (l, addr) = listener().await;
    let (tx, rx) = oneshot::channel();
    let mut stats = Stats::default();
    let operation = search(LOCAL, vec![addr; 64], rx, |_, _| {}, &mut stats);
    let observe = async {
        let mut sockets = Vec::new();
        for _ in 0..PARALLEL {
            sockets.push(l.accept().await.unwrap());
        }
        assert!(
            timeout(Duration::from_millis(40), l.accept())
                .await
                .is_err()
        );
        tx.send(()).unwrap();
        sockets
    };
    let (result, _sockets) = timeout(Duration::from_secs(3), async {
        tokio::join!(operation, observe)
    })
    .await
    .unwrap();
    assert_eq!(result.unwrap_err(), Fault::Cancelled);
}

const LEGACY: &str =
    r#"{"status":"success","exists":"true","size":0x100000001,"size_hex":"100000001"}"#;

#[tokio::test]
async fn manual_and_discovery_agree_when_optional_status_is_silent() {
    let (l, addr) = listener().await;
    let app = Router::new()
        .route("/api/is_exists", post(|| async { LEGACY }))
        .route(
            "/api/status",
            get(|| async { std::future::pending::<String>().await }),
        );
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    let receiver = Receiver::build(LOCAL, addr, Profile::Classic, Duration::from_secs(5)).unwrap();
    assert_eq!(
        receiver.lookup("CUSA00001").await,
        crate::Lookup::Present {
            bytes: Some(4294967297)
        }
    );
    assert_eq!(receiver.probe().await.unwrap().profile, Profile::Classic);
    let (_tx, rx) = oneshot::channel();
    let mut stats = Stats::default();
    let hits = search(LOCAL, vec![addr], rx, |_, _| {}, &mut stats)
        .await
        .unwrap();
    assert_eq!(
        (stats.status_timeout, stats.accepted, stats.unavailable),
        (1, 1, 1)
    );
    assert_eq!(
        hits.len(),
        1,
        "validated Classic lookup lost during identification"
    );
    assert_eq!(hits[0].detection.profile, Profile::Classic);
    assert!(hits[0].detection.version.is_none());
}

fn client(addr: SocketAddrV4) -> Receiver {
    Receiver::with_timeouts(LOCAL, addr, Profile::Classic, CONNECT, ENDPOINT).unwrap()
}

#[tokio::test]
async fn classic_path_accepts_slow_legacy_lookup_without_optional_get() {
    let (l, addr) = listener().await;
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let observed = calls.clone();
    let app = Router::new()
        .route(
            "/api/is_exists",
            post(move || {
                count.fetch_add(1, Ordering::Relaxed);
                async {
                    tokio::time::sleep(Duration::from_millis(680)).await;
                    LEGACY
                }
            }),
        )
        .route(
            "/api/status",
            get(move || {
                calls.fetch_add(100, Ordering::Relaxed);
                async { "unexpected" }
            }),
        );
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    let receiver = client(addr);
    let mut stats = Stats::default();
    let d = stats
        .record(probe(&receiver, try_status(12800)).await)
        .unwrap();
    assert_eq!(d.profile, Profile::Classic);
    assert_eq!(d.capabilities.status, Support::Unverified);
    assert!(d.version.is_none());
    assert_eq!((stats.skipped, stats.accepted), (1, 1));
    assert_eq!(receiver.probe().await.unwrap().profile, Profile::Classic);
    assert_eq!(observed.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn unsupported_status_and_unexpected_error_pages_keep_lookup_only_compatibility() {
    for (code, body) in [
        (405, ""),
        (500, "unavailable"),
        (501, ""),
        (200, "<html>unsupported</html>"),
        (200, r#"{"status":"fail","error":1}"#),
    ] {
        let (l, addr) = listener().await;
        let app = Router::new()
            .route("/api/is_exists", post(|| async { LEGACY }))
            .route(
                "/api/status",
                get(move || async move { (axum::http::StatusCode::from_u16(code).unwrap(), body) }),
            );
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        let mut stats = Stats::default();
        let d = stats
            .record(probe(&client(addr), try_status(12801)).await)
            .unwrap();
        assert_eq!(d.profile, Profile::Classic);
        assert_eq!(d.capabilities.receiver_log, Support::Unverified);
        assert_eq!(stats.unavailable, 1);
        assert!(d.version.is_none());
    }
}

#[tokio::test]
async fn close_on_status_after_valid_post_keeps_classic() {
    let (l, addr) = listener().await;
    let server = tokio::spawn(async move {
        let (mut first, _) = l.accept().await.unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"}") {
            request.push(first.read_u8().await.unwrap());
            assert!(request.len() < 2048);
        }
        assert!(request.starts_with(b"POST /api/is_exists "));
        first
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{LEGACY}",
                    LEGACY.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
        drop(first);
        let (mut second, _) = l.accept().await.unwrap();
        let mut prefix = [0; 16];
        second.read_exact(&mut prefix).await.unwrap();
        assert_eq!(&prefix, b"GET /api/status ");
        // Unsupported endpoint closes the new socket without an HTTP response.
    });
    let mut stats = Stats::default();
    let d = stats
        .record(probe(&client(addr), try_status(12801)).await)
        .unwrap();
    timeout(Duration::from_secs(2), server)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(d.profile, Profile::Classic);
    assert_eq!(
        (stats.lookup_ok, stats.unavailable, stats.status_timeout),
        (1, 1, 0)
    );
}

#[tokio::test]
async fn neither_port_policy_accepts_tcp_or_malformed_lookup_as_proof() {
    for reply in [
        "plain text",
        "{}",
        r#"{"exists":true}"#,
        r#"{"status":"success","exists":"yes"}"#,
        r#"{"status":"success","exists":true,"error":0x15}"#,
        r#"{"status":"fail","exists":false}"#,
        r#"{"status":"success","exists":true,"size":0xzzz}"#,
    ] {
        let (l, addr) = listener().await;
        let app = Router::new().route("/api/is_exists", post(move || async move { reply }));
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        let r = client(addr);
        assert!(r.probe().await.is_err());
        for optional in [try_status(12800), try_status(12801)] {
            let mut stats = Stats::default();
            assert!(stats.record(probe(&r, optional).await).is_none());
            assert_eq!(
                (stats.tcp_ok, stats.lookup_failed, stats.accepted),
                (1, 1, 0)
            );
        }
    }
}

#[tokio::test]
async fn cancellation_during_optional_get_cannot_publish_partial_candidate() {
    let (l, addr) = listener().await;
    let entered = Arc::new(tokio::sync::Notify::new());
    let signal = entered.clone();
    let app = Router::new()
        .route("/api/is_exists", post(|| async { LEGACY }))
        .route(
            "/api/status",
            get(move || {
                signal.notify_one();
                std::future::pending::<String>()
            }),
        );
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    let (tx, rx) = oneshot::channel();
    let mut stats = Stats::default();
    let operation = search(LOCAL, vec![addr], rx, |_, _| {}, &mut stats);
    let (result, ()) = timeout(Duration::from_secs(3), async {
        tokio::join!(operation, async {
            entered.notified().await;
            tx.send(()).unwrap();
        })
    })
    .await
    .unwrap();
    assert_eq!(result.unwrap_err(), Fault::Cancelled);
    assert_eq!(stats.accepted, 0);
}

#[tokio::test]
async fn late_status_cannot_extend_endpoint_budget_or_confirm_capabilities() {
    let (l, addr) = listener().await;
    let app=Router::new()
        .route("/api/is_exists",post(||async {
            tokio::time::sleep(Duration::from_millis(450)).await;
            LEGACY
        }))
        .route("/api/status",get(move ||async move {
            tokio::time::sleep(Duration::from_millis(1100)).await;
            Json(json!({"status":"success","author":"fixture","version":"3.58","service":"PS4 Remote Package Installer","port":addr.port()}))
        }));
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    let mut stats = Stats::default();
    let d = stats
        .record(probe(&client(addr), try_status(12801)).await)
        .unwrap();
    assert_eq!(stats.status_timeout, 1);
    assert_eq!(d.profile, Profile::Classic);
    assert!(d.version.is_none());
    assert_eq!(d.capabilities.receiver_log, Support::Unverified);
}

#[test]
fn fixed_workload_bound_and_sanitized_summary() {
    let nic = adapter([192, 168, 5, 1], [255, 255, 255, 0]);
    let mut stats = Stats::default();
    let peers = targets(nic.ip, &[nic], &mut stats).unwrap();
    assert_eq!(peers.len(), 506);
    assert_eq!(
        peers.iter().filter(|a| a.port() != CLASSIC_PORT).count(),
        253
    );
    assert_eq!(stats.excluded, 3);
    for result in [
        None,
        Some(Fault::Cancelled),
        Some(Fault::Interface),
        Some(Fault::SubnetTooLarge),
    ] {
        let line = stats.summary(result);
        assert!(line.len() < 400);
        assert!(
            line.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b" _=".contains(&c))
        );
        assert!(!line.contains("192168") && !line.contains("cusa"));
    }
}

#[test]
fn directed_broadcast_follows_selected_mask_and_mode() {
    let a = adapter([192, 168, 1, 130], [255, 255, 255, 240]);
    let b = adapter([10, 1, 2, 1], [255, 255, 255, 0]);
    let mut stats = Stats::default();
    let local = a.ip;
    let adapters = [b, a];
    let plan = Plan::new(local, &adapters, false, &mut stats).unwrap();
    assert_eq!(plan.broadcast.unwrap().to_string(), "192.168.1.143:987");
    assert_eq!(plan.endpoints[0].port(), 12800);
    assert_eq!(plan.endpoints[1].port(), 12801);
    assert!(
        Plan::new(local, &adapters, true, &mut stats)
            .unwrap()
            .broadcast
            .is_none()
    );
}

async fn synthetic(
    endpoints: Vec<SocketAddrV4>,
    title: &str,
    count: usize,
) -> (Plan, tokio::task::JoinHandle<()>) {
    let udp = tokio::net::UdpSocket::bind((LOCAL, 0)).await.unwrap();
    let broadcast = Some(SocketAddrV4::new(LOCAL, udp.local_addr().unwrap().port()));
    let mut reply="HTTP/1.1 200 Ok\nhost-type:PS4\nhost-name:Fixture\ndevice-discovery-protocol-version:00020020\n".to_owned();
    if !title.is_empty() {
        reply.push_str(&format!("running-app-titleid:{title}\n"))
    }
    let server = tokio::spawn(async move {
        let mut buf = [0; 512];
        let (len, from) = udp.recv_from(&mut buf).await.unwrap();
        assert_eq!(from.ip(), LOCAL);
        assert_ne!(from.port(), 987);
        assert_eq!(
            &buf[..len],
            b"SRCH * HTTP/1.1\ndevice-discovery-protocol-version:00020020\n"
        );
        for _ in 0..count {
            udp.send_to(reply.as_bytes(), from).await.unwrap();
        }
        if count == 0 {
            tokio::time::sleep(Duration::from_millis(1050)).await
        }
    });
    (
        Plan {
            local: LOCAL,
            broadcast,
            endpoints,
        },
        server,
    )
}

async fn run_plan(plan: Plan, stats: &mut Stats) -> Vec<Hit> {
    let (_tx, rx) = oneshot::channel();
    timeout(Duration::from_secs(5), plan.run(rx, |_, _, _| {}, stats))
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn known_titles_prioritize_and_stop_after_success() {
    let a = mock("classic").await;
    let b = mock("raw").await;
    for (title, expected) in [("FLTZ00003", a), ("ARIR00001", b)] {
        let (plan, server) = synthetic(vec![a, b], title, 2).await;
        let mut stats = Stats::default();
        let hits = run_plan(plan, &mut stats).await;
        server.await.unwrap();
        assert_eq!(
            (stats.sent, stats.valid, stats.unique, stats.endpoints),
            (1, 2, 1, 1)
        );
        assert_eq!(hits[0].receivers[0].port, expected.port());
        assert!(
            !stats.fallback
                && !stats.summary(None).contains("Fixture")
                && !stats.summary(None).contains(title)
        );
    }
}

#[tokio::test]
async fn alternate_port_requires_status_for_raw_capabilities() {
    for kind in ["classic", "raw", "wrong"] {
        let (plan, server) = synthetic(
            vec![mock(kind).await, mock("foreign").await],
            "ARIR00001",
            1,
        )
        .await;
        let mut stats = Stats::default();
        let hits = run_plan(plan, &mut stats).await;
        server.await.unwrap();
        assert_eq!(stats.endpoints, 2);
        assert_eq!(stats.rawblue, usize::from(kind == "raw"));
        assert_eq!(hits[0].receivers.is_empty(), kind == "wrong");
        assert_eq!(stats.target_failed, 1 + usize::from(kind == "wrong"));
    }
}

#[tokio::test]
async fn unknown_app_checks_both_ports_and_preserves_unverified_console() {
    for title in ["CUSA00002", ""] {
        let (plan, server) =
            synthetic(vec![mock("foreign").await, mock("foreign").await], title, 1).await;
        let mut stats = Stats::default();
        let hits = run_plan(plan, &mut stats).await;
        server.await.unwrap();
        assert!(hits[0].console.is_some() && hits[0].receivers.is_empty());
        assert_eq!((stats.target_failed, stats.fallback), (2, false));
    }
}

#[tokio::test]
async fn silence_and_explicit_search_use_tcp() {
    let (plan, server) = synthetic(vec![mock("classic").await], "", 0).await;
    let mut stats = Stats::default();
    let hits = run_plan(plan, &mut stats).await;
    server.await.unwrap();
    assert!(stats.fallback && stats.native_ms >= 950 && hits[0].console.is_none());
    let mut stats = Stats::default();
    let hits = run_plan(
        Plan {
            local: LOCAL,
            broadcast: None,
            endpoints: vec![mock("raw").await],
        },
        &mut stats,
    )
    .await;
    assert_eq!((stats.sent, stats.rawblue, hits.len()), (0, 1, 1));
}

#[tokio::test]
async fn cancel_udp_and_targeted_http_drops_operation() {
    for native in [true, false] {
        let (l, addr) = listener().await;
        let (plan, server) = synthetic(vec![addr], "", 1).await;
        let (tx, rx) = oneshot::channel();
        let mut stats = Stats::default();
        let stop = async {
            server.await.unwrap();
            if !native {
                let (_stream, _) = l.accept().await.unwrap();
                tx.send(()).unwrap();
            } else {
                tx.send(()).unwrap();
            }
        };
        let (r, ()) = timeout(Duration::from_secs(2), async {
            tokio::join!(plan.run(rx, |_, _, _| {}, &mut stats), stop)
        })
        .await
        .unwrap();
        assert_eq!(r.unwrap_err(), Fault::Cancelled);
        assert!(!stats.fallback);
    }
}

#[tokio::test]
async fn response_flood_is_capped() {
    let (plan, server) = synthetic(vec![mock("classic").await], "FLTZ00003", 80).await;
    let mut stats = Stats::default();
    let hits = run_plan(plan, &mut stats).await;
    server.await.unwrap();
    assert_eq!((stats.received, stats.endpoints, hits.len()), (64, 1, 1));
}

#[tokio::test]
async fn targeted_budget_accepts_slow_lookup_but_bounds_silence() {
    let (l, slow) = listener().await;
    let app = Router::new().route(
        "/api/is_exists",
        post(|| async {
            tokio::time::sleep(Duration::from_millis(1450)).await;
            LEGACY
        }),
    );
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    let (_held, silent) = listener().await;
    for (addr, accepted) in [(slow, 1), (silent, 0)] {
        let (plan, server) = synthetic(vec![addr], "FLTZ00003", 1).await;
        let mut stats = Stats::default();
        let hits = run_plan(plan, &mut stats).await;
        server.await.unwrap();
        assert_eq!(hits[0].receivers.len(), accepted);
        assert_eq!(stats.lookup_timeout, 1 - accepted);
        assert!(stats.verify_ms < 3800);
    }
}
