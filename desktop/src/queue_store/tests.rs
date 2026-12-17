use super::*;
use nexus_engine::{PackageRef, queue::Queue};
use std::fs;
use tempfile::{TempDir, tempdir};

fn setup() -> (TempDir, Store, Queue) {
    let dir = tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let path = dir.path().join("synthetic.pkg");
    let mut bytes = [0u8; 2048];
    bytes[..4].copy_from_slice(b"\x7fCNT");
    bytes[0x13] = 1;
    bytes[0x1a] = 5;
    bytes[0x40..0x64].copy_from_slice(b"IV0000-TEST00001_00-0123456789ABCDEF");
    bytes[0x430..0x438].copy_from_slice(&2048u64.to_be_bytes());
    fs::write(&path, bytes).unwrap();
    let mut q = Queue::default();
    q.append(vec![PackageRef::inspect(&path).unwrap()]).unwrap();
    (dir, store, q)
}
fn snap(q: &Queue, g: u64) -> Snapshot {
    Snapshot::capture(q, g, |_| None).unwrap()
}
fn historical(e: Evidence) -> Snapshot {
    match e {
        Evidence::Historical(s) => s,
        _ => panic!("expected historical evidence"),
    }
}

#[test]
fn storage_directory_cannot_be_substituted_through_an_ancestor() {
    let d = tempdir().unwrap();
    let parent = d.path().join("parent");
    fs::create_dir(&parent).unwrap();
    let dir = parent.join("local.pkgnexus.desktop");
    let guard = Store::application(&dir).unwrap();
    #[cfg(windows)]
    assert!(fs::rename(&parent, d.path().join("renamed")).is_err());
    drop(guard);
    let link = d.path().join("alias");
    #[cfg(windows)]
    if let Err(e) = std::os::windows::fs::symlink_dir(&parent, &link) {
        if e.raw_os_error() == Some(1314) {
            eprintln!("Symlink creation privilege unavailable. Ancestor rename check completed.");
            return;
        }
        panic!("unexpected symlink error: {e}");
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&parent, &link).unwrap();
    assert!(Store::application(&link.join("local.pkgnexus.desktop")).is_err());
}

#[test]
fn ownership_survives_replacement_and_releases_on_drop() {
    let (d, mut store, q) = setup();
    store.save(&snap(&q, 1)).unwrap();
    store.save(&snap(&q, 2)).unwrap();
    assert!(Store::open(d.path()).is_err());
    #[cfg(windows)]
    assert!(fs::remove_file(d.path().join("queue.lock")).is_err());
    drop(store);
    assert!(Store::open(d.path()).is_ok());
}

#[test]
fn monotonic_across_reopen_and_out_of_order_delivery() {
    let (d, mut store, q) = setup();
    store.save(&snap(&q, 1)).unwrap();
    store.save(&snap(&q, 4)).unwrap();
    drop(store);
    let mut store = Store::open(d.path()).unwrap();
    for generation in [4, 2, 3] {
        assert!(matches!(
            store.save(&snap(&q, generation)),
            Err(Error::Stale)
        ));
    }
    let review = store.inspect().unwrap();
    assert_eq!(historical(review.primary), snap(&q, 4));
    assert_eq!(historical(review.backup), snap(&q, 1));
}

#[test]
fn corrupted_or_missing_primary_never_promotes_backup() {
    let (d, mut store, q) = setup();
    store.save(&snap(&q, 1)).unwrap();
    store.save(&snap(&q, 2)).unwrap();
    let primary = d.path().join("queue.json");
    fs::write(&primary, b"{").unwrap();
    let review = store.inspect().unwrap();
    assert!(matches!(review.primary, Evidence::Invalid(Invalid::Format)));
    assert_eq!(historical(review.backup), snap(&q, 1));
    assert!(matches!(store.save(&snap(&q, 3)), Err(Error::NeedsReview)));
    fs::remove_file(primary).unwrap();
    assert!(matches!(store.save(&snap(&q, 4)), Err(Error::NeedsReview)));
    fs::write(d.path().join("queue.json.bak"), b"{").unwrap();
    assert!(matches!(
        store.inspect().unwrap().backup,
        Evidence::Invalid(_)
    ));
    assert!(matches!(store.save(&snap(&q, 5)), Err(Error::NeedsReview)));
}

#[test]
fn damaged_backup_both_corrupt_and_oversize_are_preserved() {
    let (d, mut store, q) = setup();
    store.save(&snap(&q, 1)).unwrap();
    let backup = d.path().join("queue.json.bak");
    fs::write(&backup, b"{").unwrap();
    assert!(matches!(store.save(&snap(&q, 2)), Err(Error::NeedsReview)));
    let primary = d.path().join("queue.json");
    fs::write(&primary, b"bad").unwrap();
    assert!(matches!(store.save(&snap(&q, 3)), Err(Error::NeedsReview)));
    File::create(&primary)
        .unwrap()
        .set_len(MAX_BYTES as u64 + 1)
        .unwrap();
    assert!(matches!(
        store.inspect().unwrap().primary,
        Evidence::Invalid(Invalid::Size)
    ));
    assert!(matches!(store.save(&snap(&q, 4)), Err(Error::NeedsReview)));
    assert_eq!(fs::read(backup).unwrap(), b"{");
}

#[test]
fn future_schema_in_either_slot_blocks_even_clear() {
    for slot in ["queue.json", "queue.json.bak"] {
        let (d, mut store, q) = setup();
        store.save(&snap(&q, 1)).unwrap();
        let path = d.path().join(slot);
        let future = br#"{"schema_version":2,"new_field":true}"#;
        fs::write(&path, future).unwrap();
        assert!(matches!(
            store.save(&snap(&Queue::default(), 2)),
            Err(Error::NeedsReview)
        ));
        assert_eq!(fs::read(path).unwrap(), future);
    }
}

#[test]
fn interruption_before_primary_replace_keeps_committed_snapshot() {
    let (d, mut store, q) = setup();
    store.save(&snap(&q, 1)).unwrap();
    let result = store.commit(&snap(&q, 2), |path, bytes| {
        if path.ends_with("queue.json") {
            fs::write(d.path().join("orphan.tmp"), &bytes[..30])?;
            return Err(io::ErrorKind::Interrupted.into());
        }
        replace(path, bytes)
    });
    assert!(matches!(result, Err(Error::Io(_))));
    drop(store);
    let mut store = Store::open(d.path()).unwrap();
    let review = store.inspect().unwrap();
    assert_eq!(historical(review.primary), snap(&q, 1));
    assert_eq!(historical(review.backup), snap(&q, 1));
    store.save(&snap(&q, 3)).unwrap();
}

#[test]
fn failed_backup_write_leaves_primary_untouched() {
    let (_d, mut store, q) = setup();
    store.save(&snap(&q, 1)).unwrap();
    let result = store.commit(&snap(&q, 2), |path, _| {
        assert!(path.ends_with("queue.json.bak"));
        Err(io::ErrorKind::PermissionDenied.into())
    });
    assert!(matches!(result, Err(Error::Io(_))));
    assert_eq!(historical(store.inspect().unwrap().primary), snap(&q, 1));
}

#[test]
fn clear_retires_old_backup_and_stale_jobs() {
    let (d, mut store, q) = setup();
    store.save(&snap(&q, 1)).unwrap();
    store.save(&snap(&q, 2)).unwrap();
    let empty = snap(&Queue::default(), 4);
    store.save(&empty).unwrap();
    assert!(matches!(store.save(&snap(&q, 3)), Err(Error::Stale)));
    let review = store.inspect().unwrap();
    assert_eq!(historical(review.primary), empty);
    assert_eq!(historical(review.backup), empty);
    fs::write(d.path().join("queue.json"), b"bad").unwrap();
    assert!(
        historical(store.inspect().unwrap().backup)
            .items()
            .is_empty()
    );
    assert!(matches!(store.save(&snap(&q, 5)), Err(Error::NeedsReview)));
}

#[test]
fn interrupted_clear_blocks_older_primary() {
    let (d, mut store, q) = setup();
    store.save(&snap(&q, 1)).unwrap();
    let empty = snap(&Queue::default(), 2);
    let result = store.commit(&empty, |path, bytes| {
        if path.ends_with("queue.json") {
            return Err(io::ErrorKind::Interrupted.into());
        }
        replace(path, bytes)
    });
    assert!(matches!(result, Err(Error::Io(_))));
    drop(store);
    let mut store = Store::open(d.path()).unwrap();
    assert_eq!(historical(store.inspect().unwrap().backup), empty);
    assert!(matches!(store.save(&snap(&q, 3)), Err(Error::NeedsReview)));
}

#[cfg(windows)]
#[test]
fn windows_replace_denied_by_existing_handle() {
    use std::os::windows::fs::OpenOptionsExt;
    let (dir, mut store, q) = setup();
    store.save(&snap(&q, 1)).unwrap();
    let handle = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(dir.path().join("queue.json"))
        .unwrap();
    assert!(matches!(store.save(&snap(&q, 2)), Err(Error::Io(_))));
    drop(handle);
    assert_eq!(historical(store.inspect().unwrap().primary), snap(&q, 1));
    store.save(&snap(&q, 3)).unwrap();
}

#[test]
fn independent_process_cannot_take_lock() {
    const PROBE: &str = "NEXUS_TEST_LOCK_PROBE_DIR";
    if let Some(dir) = std::env::var_os(PROBE) {
        assert!(Store::open(Path::new(&dir)).is_err());
        println!("writer excluded");
        return;
    }
    let (d, _store, _q) = setup();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "queue_store::tests::independent_process_cannot_take_lock",
            "--nocapture",
        ])
        .env(PROBE, d.path())
        .output()
        .unwrap();
    assert!(
        child.status.success()
            && String::from_utf8_lossy(&child.stdout).contains("writer excluded")
    );
}

#[test]
fn removing_the_primary_during_ownership_blocks_writes() {
    let (d, mut store, q) = setup();
    store.save(&snap(&q, 7)).unwrap();
    fs::remove_file(d.path().join("queue.json")).unwrap();
    assert!(matches!(store.save(&snap(&q, 5)), Err(Error::NeedsReview)));
}

fn archive(dir: &Path) -> PathBuf {
    fs::read_dir(dir)
        .unwrap()
        .flatten()
        .find(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("queue-history-")
        })
        .unwrap()
        .path()
}

#[test]
fn recovery_archives_damaged_slots_and_requires_exact_evidence() {
    let (d, mut store, _) = setup();
    let primary = d.path().join("queue.json");
    let backup = d.path().join("queue.json.bak");
    fs::write(&primary, b"{bad").unwrap();
    fs::write(&backup, b"different").unwrap();
    let old = store.originals().unwrap();
    let next = snap(&Queue::default(), 1);
    fs::write(&backup, b"modified").unwrap();
    assert!(matches!(
        store.resolve(&old, &next, true),
        Err(Error::NeedsReview)
    ));
    assert_eq!(fs::read(&primary).unwrap(), b"{bad");
    let current = store.originals().unwrap();
    store.resolve(&current, &next, true).unwrap();
    let history = archive(d.path());
    assert_eq!(fs::read(history.join("queue.json")).unwrap(), b"{bad");
    assert_eq!(
        fs::read(history.join("queue.json.bak")).unwrap(),
        b"modified"
    );
    assert_eq!(store.inspect().unwrap().committed_generation().unwrap(), 1);
}

#[test]
fn recovery_cannot_discard_future_or_exhausted_storage() {
    for slot in ["queue.json", "queue.json.bak"] {
        let (d, mut store, q) = setup();
        let file = d.path().join(slot);
        for bytes in [
            br#"{"schema_version":42,"future":true}"#.to_vec(),
            snap(&q, u64::MAX).encode().unwrap(),
        ] {
            fs::write(&file, &bytes).unwrap();
            let old = store.originals().unwrap();
            assert!(old.review().protected());
            assert!(
                store
                    .resolve(&old, &snap(&Queue::default(), 2), true)
                    .is_err()
            );
            assert_eq!(fs::read(&file).unwrap(), bytes);
        }
    }
}

#[test]
fn interrupted_repair_or_discard_keeps_originals_and_blocks_replay() {
    for discard in [true, false] {
        let (d, mut store, q) = setup();
        let primary = d.path().join("queue.json");
        let backup = d.path().join("queue.json.bak");
        let prior = snap(&q, 7).encode().unwrap();
        fs::write(&primary, &prior).unwrap();
        fs::write(&backup, if discard { prior.as_slice() } else { b"broken" }).unwrap();
        let old = store.originals().unwrap();
        let next = if discard {
            snap(&Queue::empty_after(1), 8)
        } else {
            snap(&q, 8)
        };
        let result = store.resolve_with(&old, &next, true, |path, bytes| {
            if path == primary {
                return Err(io::ErrorKind::Interrupted.into());
            }
            replace(path, bytes)
        });
        assert!(matches!(result, Err(Error::Io(_))));
        assert_eq!(
            fs::read(archive(d.path()).join("queue.json")).unwrap(),
            prior
        );
        assert_eq!(fs::read(&primary).unwrap(), prior);
        drop(store);
        let mut reopened = Store::open(d.path()).unwrap();
        let conflict = reopened.originals().unwrap();
        assert!(conflict.review().committed_generation().is_err());
        assert!(reopened.save(&snap(&q, 9)).is_err());
        assert!(
            reopened
                .resolve(&conflict, &snap(&Queue::default(), 9), true)
                .is_err()
        );
        reopened
            .resolve(&conflict, &snap(&Queue::empty_after(1), 9), true)
            .unwrap();
        assert_eq!(
            reopened.inspect().unwrap().committed_generation().unwrap(),
            9
        );
    }
}

#[test]
fn damaged_records_can_only_raise_repair_counters() {
    let (d, mut store, q) = setup();
    store.save(&snap(&q, 4)).unwrap();
    fs::write(
        d.path().join("queue.json.bak"),
        br#"{"schema_version":1,"generation":18,"last_id":53,"items":[{}]}"#,
    )
    .unwrap();
    let old = store.originals().unwrap();
    assert_eq!(old.review().limits(), (18, 53));
    assert!(
        store
            .resolve(&old, &snap(&Queue::empty_after(53), 18), true)
            .is_err()
    );
    assert!(
        store
            .resolve(&old, &snap(&Queue::empty_after(52), 19), true)
            .is_err()
    );
    store
        .resolve(&old, &snap(&Queue::empty_after(53), 19), true)
        .unwrap();
    assert_eq!(store.inspect().unwrap().limits(), (19, 53));
}
