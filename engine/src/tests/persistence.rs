use super::*;
use crate::queue::{Edit, Queue, Status, persistence::*};
use base64::{Engine, engine::general_purpose::STANDARD};

fn populated() -> Queue {
    let (dir, package) = fixture(2048);
    drop(package);
    let mut refs = Vec::new();
    for name in ["🎮試験.pkg", "second.pkg", "third.pkg"] {
        let path = dir.path().join(name);
        std::fs::copy(dir.path().join("example.PKG"), &path).unwrap();
        refs.push(PackageRef::inspect(&path).unwrap());
    }
    let mut queue = Queue::default();
    queue.append(refs).unwrap();
    queue.edit(Edit::Move { id: 3, target: 1 }).unwrap();
    queue.edit(Edit::Remove(vec![2])).unwrap();
    queue
}

fn attempt() -> Attempt {
    Attempt {
        number: 1,
        phase: AttemptPhase::Tracking,
        submitted_at_ms: 1_800_000_000_000,
        destination: Destination {
            profile: Profile::Classic,
            local: Ipv4Addr::new(192, 168, 1, 2),
            remote: Ipv4Addr::new(192, 168, 1, 3),
            port: 12800,
        },
        task_id: Some(i32::MAX as u32),
        received: Some(1024),
        total: Some(2048),
    }
}

fn roundtrip(s: Snapshot) -> Snapshot {
    let result = Snapshot::decode(&s.encode().unwrap()).unwrap();
    assert_eq!(result, s);
    result
}

#[test]
fn empty_order_and_outcomes() {
    let mut q = populated();
    q.begin(q.revision, false).unwrap();
    let active = roundtrip(Snapshot::capture(&q, 1, |_| None).unwrap());
    assert_eq!(active.active(), Some(3));
    q.update(Report {
        stage: Stage::ReportedComplete,
        ..Default::default()
    });
    q.begin(q.revision, true).unwrap();
    q.update(Report {
        stage: Stage::Failed,
        fault: Some(Fault::ConsoleError(RpiCode(u32::MAX))),
        ..Default::default()
    });
    let s = roundtrip(Snapshot::capture(&q, u64::MAX, |_| Some(attempt())).unwrap());
    assert_eq!(s.blocked(), Some(1));
    assert_eq!(
        s.items()
            .iter()
            .map(|r| (r.id, r.status))
            .collect::<Vec<_>>(),
        [(3, Status::ReportedComplete), (1, Status::Failed)]
    );
    assert_eq!(
        s.items()[1]
            .source
            .historical_path()
            .unwrap()
            .file_name()
            .unwrap(),
        "🎮試験.pkg"
    );
    assert_eq!(
        s.items()[1].fault,
        Some(Fault::ConsoleError(RpiCode(u32::MAX)))
    );
    q.edit(Edit::Clear).unwrap();
    let empty = roundtrip(Snapshot::capture(&q, 10, |_| None).unwrap());
    assert_eq!(empty.last_id(), 3);
    assert!(empty.items().is_empty());
}

fn data() -> Value {
    let snapshot = Snapshot::capture(&populated(), 1, |_| Some(attempt())).unwrap();
    serde_json::from_slice(&snapshot.encode().unwrap()).unwrap()
}

fn decode(v: &Value) -> std::result::Result<Snapshot, Invalid> {
    Snapshot::decode(&serde_json::to_vec(v).unwrap())
}

#[test]
fn maximum_and_one_over() {
    let mut v = data();
    v["last_id"] = json!(scan::LIMIT + 1);
    let mut item = v["items"][0].clone();
    let mut items = Vec::new();
    for id in 1..=scan::LIMIT {
        item["id"] = json!(id);
        items.push(item.clone());
    }
    v["items"] = Value::Array(items);
    assert_eq!(roundtrip(decode(&v).unwrap()).items().len(), scan::LIMIT);
    item["id"] = json!(scan::LIMIT + 1);
    v["items"].as_array_mut().unwrap().push(item);
    assert!(decode(&v).is_err());
}

#[test]
fn rejects_malformed_oversize_future_and_unknown_fields() {
    for bytes in [
        b"{".as_slice(),
        b"null",
        b"{}",
        b"[]",
        b"not json",
        br#"{"schema_version":1,"schema_version":1}"#,
    ] {
        assert!(Snapshot::decode(bytes).is_err());
    }
    assert_eq!(
        Snapshot::decode(&vec![b' '; MAX_BYTES + 1]),
        Err(Invalid::Size)
    );
    for version in [0, 2, u64::MAX] {
        assert_eq!(
            decode(&json!({"schema_version":version,"future":true})),
            Err(Invalid::Version(version))
        );
    }
    let mut v = data();
    for key in [
        "callback_url",
        "token",
        "credentials",
        "automatic",
        "handle",
    ] {
        v["items"][0][key] = json!(true);
        assert!(decode(&v).is_err());
        v["items"][0].as_object_mut().unwrap().remove(key);
    }
}

#[test]
fn invalid_ids_references_bounds_and_fingerprints() {
    let v = data();
    for (pointer, value) in [
        ("/generation", json!(0)),
        ("/last_id", json!(2)),
        ("/last_id", json!(1u64 << 53)),
        ("/items/0/id", json!(0)),
        ("/items/0/id", json!(1)),
        ("/items/0/id", json!(-1)),
        ("/active", json!(9)),
        ("/blocked", json!(9)),
        ("/active", json!(1)),
        ("/blocked", json!(3)),
        ("/items/0/status", json!("Transferring")),
        ("/items/0/status", json!("Failed")),
        ("/items/0/percent", json!(101)),
        ("/items/0/size", json!(2049)),
        ("/items/0/content_id", json!("bad")),
        ("/items/0/source/header", json!("bad")),
        ("/items/0/attempt/number", json!(0)),
        ("/items/0/attempt/phase", json!("Intent")),
        ("/items/0/attempt/task_id", json!(2147483648u32)),
        ("/items/0/attempt/destination/port", json!(65536)),
        ("/items/0/attempt/destination/remote", json!("8.8.8.8")),
        ("/items/0/attempt/received", json!(2049)),
    ] {
        let mut bad = v.clone();
        *bad.pointer_mut(pointer).unwrap() = value;
        assert!(decode(&bad).is_err(), "{pointer}");
    }
    let mut both = v;
    both["active"] = json!(3);
    both["blocked"] = json!(1);
    both["items"][0]["status"] = json!("Transferring");
    both["items"][1]["status"] = json!("Uncertain");
    assert!(decode(&both).is_err());
}

#[test]
fn big_numbers_and_missing_sources_are_inert() {
    let mut v = data();
    let item = &mut v["items"][0];
    let size = i64::MAX as u64;
    item["size"] = json!(size);
    item["source"]["header"] = json!(STANDARD.encode(header(size)));
    item["source"]["identity"] = json!([u64::MAX, u64::MAX, 0]);
    item["attempt"]["total"] = json!(size);
    item["attempt"]["received"] = json!(size - 1);
    // populated() has dropped its temporary directory. Trap even unsuccessful
    // attempts to enter package or receiver APIs on this decoding thread.
    FORBID_QUEUE_IO.set(true);
    let s = roundtrip(decode(&v).unwrap());
    FORBID_QUEUE_IO.set(false);
    assert_eq!(s.items()[0].size, size);
    assert_eq!(
        s.items()[0].attempt.as_ref().unwrap().received,
        Some(size - 1)
    );
}

#[cfg(windows)]
#[test]
fn unc_and_unpaired_surrogate_roundtrip_without_io() {
    use std::os::windows::ffi::OsStrExt;
    let mut v = data();
    let mut wide: Vec<_> = r"\\offline.invalid\share\".encode_utf16().collect();
    wide.push(0xd800);
    wide.extend("third.pkg".encode_utf16());
    v["items"][0]["name"] = json!("�third.pkg");
    v["items"][0]["source"]["path_utf16le"] = json!(
        STANDARD.encode(
            wide.iter()
                .flat_map(|n| n.to_le_bytes())
                .collect::<Vec<_>>()
        )
    );
    FORBID_QUEUE_IO.set(true);
    let s = roundtrip(decode(&v).unwrap());
    FORBID_QUEUE_IO.set(false);
    assert!(
        s.items()[0]
            .source
            .historical_path()
            .unwrap()
            .as_os_str()
            .encode_wide()
            .eq(wide)
    );
    v["items"][0]["source"]["path_utf16le"] = json!("AQ==");
    assert!(decode(&v).is_err());
}

#[test]
fn prospective_attempt_without_id_cannot_contain_progress() {
    let q = populated();
    let mut a = attempt();
    a.phase = AttemptPhase::SubmissionUnknown;
    a.task_id = None;
    assert_eq!(
        Snapshot::capture(&q, 1, |_| Some(a.clone())),
        Err(Invalid::Inconsistent)
    );
    a.received = None;
    a.total = None;
    let snapshot = roundtrip(Snapshot::capture(&q, 1, |_| Some(a.clone())).unwrap());
    assert_eq!(snapshot.items()[0].attempt.as_ref(), Some(&a));
}
