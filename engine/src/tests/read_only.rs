use super::*;
use Lookup::{NotPresent, Present, Unknown};

async fn lookup(reply: &'static str) -> Lookup {
    let r = probe_server(
        Router::new().route(
            "/api/is_exists",
            post(move |Json(v): Json<Value>| async move {
                assert_eq!(v, json!({"title_id":"CUSA05794"}));
                reply
            }),
        ),
        Profile::Classic,
    )
    .await;
    r.lookup("CUSA05794").await
}

#[tokio::test]
async fn physical_rawblue_examples_and_invalid_ids() {
    let app = Router::new().route(
        "/api/is_exists",
        post(|Json(v): Json<Value>| async move {
            match v["title_id"].as_str().unwrap() {
                "CUSA05794" => json!({
                    "status": "success", "exists": "true",
                    "size": 15444041728u64, "size_hex": "0x398896000"
                })
                .to_string(),
                "CUSA99999" => json!({"status":"success","exists":"false"}).to_string(),
                _ => panic!("unexpected title"),
            }
        }),
    );
    let r = probe_server(app, Profile::Rawblue).await;
    assert_eq!(
        r.lookup("CUSA05794").await,
        Present {
            bytes: Some(15444041728)
        }
    );
    assert_eq!(r.lookup("CUSA99999").await, NotPresent);
    for id in [
        "",
        "cusa05794",
        "CUSA12",
        "../CUSA01",
        "CUSA0000X",
        "CUSA05794\n",
        "CUSA057940",
    ] {
        assert_eq!(r.lookup(id).await, Unknown(Fault::InvalidTitle));
    }
}

#[tokio::test]
async fn legacy_sizes_and_unavailable_sentinels() {
    for s in [
        r#"{"status":"success","exists":true,"size":0x100000001}"#,
        r#"{"status":"success","exists":true,"size":"4294967297","size_hex":"100000001"}"#,
        r#"{"status":"success","exists":"true","size":"0X100000001"}"#,
    ] {
        assert_eq!(
            lookup(s).await,
            Present {
                bytes: Some(4294967297)
            }
        );
    }
    for s in [
        r#"{"status":"success","exists":true}"#,
        r#"{"status":"success","exists":true,"size":null}"#,
        r#"{"status":"success","exists":true,"size":-1,"size_hex":"0xffffffffffffffff"}"#,
        r#"{"status":"success","exists":true,"size":18446744073709551615}"#,
        r#"{"status":"success","exists":true,"size":0xffffffffffffffff}"#,
    ] {
        assert_eq!(lookup(s).await, Present { bytes: None });
    }
    assert_eq!(
        lookup(r#"{"status":"success","exists":false}"#).await,
        NotPresent
    );
}

#[tokio::test]
async fn bad_sizes_preserve_presence_and_preflight() {
    for s in [
        r#"{"status":"success","exists":true,"size":10,"size_hex":"0x11"}"#,
        r#"{"status":"success","exists":true,"size":-1,"size_hex":"0x11"}"#,
        r#"{"status":"success","exists":true,"size":18446744073709551616}"#,
        r#"{"status":"success","exists":true,"size_hex":"0x10000000000000000"}"#,
        r#"{"status":"success","exists":"true","size":-2}"#,
        r#"{"status":"success","exists":true,"size":10,"size_hex":{}}"#,
    ] {
        assert_eq!(lookup(s).await, Present { bytes: None });
        let r = probe_server(
            Router::new().route("/api/is_exists", post(move || async move { s })),
            Profile::Rawblue,
        )
        .await;
        assert!(r.probe().await.is_ok());
    }
    for s in [
        r#"{"status":"success","exists":false,"size":42}"#,
        r#"{"status":"success","exists":"false","size":"bad"}"#,
        r#"{"status":"success","exists":false,"size":2.3}"#,
    ] {
        assert_eq!(lookup(s).await, NotPresent);
    }
}

#[tokio::test]
async fn invalid_data_is_unknown_never_absent() {
    for s in [
        r#"{"status":"success","exists":0}"#,
        r#"{"status":"success","exists":"maybe","size":10}"#,
        r#"{"status":"success","size":10}"#,
        "not JSON",
    ] {
        assert_eq!(lookup(s).await, Unknown(Fault::Protocol));
    }
    assert_eq!(
        lookup(r#"{"status":"fail","exists":false}"#).await,
        Unknown(Fault::Rejected)
    );
}

#[tokio::test]
async fn unreachable_or_silent_receiver_is_unknown() {
    let l = TcpListener::bind((HOST, 0)).await.unwrap();
    let addr = SocketAddrV4::new(HOST, l.local_addr().unwrap().port());
    let r = Receiver::build(HOST, addr, Profile::Rawblue, Duration::from_millis(80)).unwrap();
    assert_eq!(r.lookup("CUSA05794").await, Unknown(Fault::Timeout));
    assert!(matches!(r.receiver_log().await, Err(Fault::Timeout)));
    drop(l);
    assert!(matches!(
        r.lookup("CUSA05794").await,
        Unknown(Fault::Network | Fault::Timeout)
    ));
}

#[tokio::test]
async fn explicit_get_log_never_enters_diagnostics() {
    const TEXT: &str = "[12:00] http://127.0.0.1/private-token/MyFile.pkg\r\n<b>untrusted</b>";
    let app = Router::new().route("/api/log", get(|| async { TEXT }));
    let r = probe_server(app, Profile::Rawblue)
        .await
        .with_diagnostics(|_| panic!("logs must bypass trace"));
    assert_eq!(r.receiver_log().await.unwrap().as_untrusted_text(), TEXT);
}

#[tokio::test]
async fn logs_fail_closed_on_status_type_size_and_encoding() {
    use axum::http::StatusCode;
    for (code, kind, bytes) in [
        (StatusCode::NOT_FOUND, "text/plain", b"missing".to_vec()),
        (StatusCode::OK, "text/html", b"<b>bad</b>".to_vec()),
        (StatusCode::OK, "text/plain", vec![0xff]),
        (StatusCode::OK, "text/plain", vec![0]),
        (StatusCode::OK, "text/plain", vec![27]),
        (StatusCode::OK, "text/plain", vec![b'x'; 65537]),
    ] {
        let app = Router::new().route(
            "/api/log",
            get(move || async move { (code, [("content-type", kind)], bytes) }),
        );
        let r = probe_server(app, Profile::Rawblue).await;
        assert!(matches!(r.receiver_log().await, Err(Fault::Protocol)));
    }
}
