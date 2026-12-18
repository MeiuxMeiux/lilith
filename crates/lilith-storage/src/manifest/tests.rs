//! Manifest tests: DB-only resolve, round-trip, debounce (temp dirs only).

use super::*;
use crate::{LocalStore, ObjectKey, ObjectStore};

pub(super) struct Fx {
    _dir: tempfile::TempDir,
    pub index: Index,
    pub bucket: LocalStore,
}

pub(super) fn fx() -> Fx {
    let dir = tempfile::tempdir().expect("tempdir");
    let index = Index::open(&dir.path().join("nocturne.db"))
        .expect("index")
        .with_base("media", "https://media.nocturne.example/")
        .expect("base");
    let root = dir.path().join("bucket");
    std::fs::create_dir(&root).expect("root");
    let bucket = LocalStore::new(&root).expect("bucket");
    Fx {
        _dir: dir,
        index,
        bucket,
    }
}

/// Put `bytes` content-addressed and record it; returns the key.
pub(super) fn add(f: &Fx, bytes: &[u8], now: i64) -> ObjectKey {
    let (key, _) = f.bucket.put_content("media", bytes).expect("put");
    let rec = ObjectRecord::of("media", "media", key.clone(), bytes);
    assert!(f.index.record(&rec, now).expect("record"));
    key
}

#[test]
fn thousand_page_views_make_zero_bucket_calls() {
    let f = fx();
    let keys: Vec<ObjectKey> = (0..10u8).map(|i| add(&f, &[i; 9], 1)).collect();
    let before = f.bucket.ops();
    for view in 0..1000 {
        let key = &keys[view % keys.len()];
        let url = f.index.resolve("media", key.as_str()).unwrap().unwrap();
        assert_eq!(url, format!("https://media.nocturne.example/{key}"));
    }
    assert_eq!(f.index.resolve("media", "media/nope").unwrap(), None);
    assert_eq!(
        f.bucket.ops(),
        before,
        "page views must not call the bucket"
    );
}

#[test]
fn manifest_round_trips_through_the_bucket() {
    let f = fx();
    add(&f, b"nocturne cover", 1);
    add(&f, b"nocturne banner", 2);
    f.index.write_manifest("media", &f.bucket).unwrap();
    let raw = f
        .bucket
        .get(&Manifest::object_key("media").unwrap())
        .unwrap();
    let read = Manifest::decode(&raw).unwrap();
    assert_eq!(read, f.index.manifest("media").unwrap());
    assert_eq!(read.entries.len(), 2);
    assert_eq!(Manifest::decode(&read.encode()).unwrap(), read);
}

#[test]
fn decode_rejects_bad_manifests() {
    let ok = "lilith-manifest 1\nbucket media\ncount 0\n";
    assert!(Manifest::decode(ok.as_bytes()).is_ok());
    for bad in [
        "",
        "lilith-manifest 2\nbucket media\ncount 0\n",
        "lilith-manifest 1\nbucket ../x\ncount 0\n",
        "lilith-manifest 1\nbucket media\ncount 1\n",
        "lilith-manifest 1\nbucket media\ncount 1\n../etc\tmedia\tab\t1\n",
    ] {
        assert!(Manifest::decode(bad.as_bytes()).is_err(), "{bad:?}");
    }
}

#[test]
fn unchanged_record_is_not_a_change() {
    let f = fx();
    let key = add(&f, b"same", 1);
    let rec = ObjectRecord::of("media", "media", key, b"same");
    assert!(!f.index.record(&rec, 5).unwrap());
}

#[test]
fn debounce_coalesces_many_changes_into_one_put() {
    let f = fx();
    let d = Debouncer::new(1_000, 10_000);
    for i in 0..50u8 {
        add(&f, &[i; 4], 100 + i64::from(i));
        d.changed("media", 100 + i64::from(i));
    }
    let start = f.bucket.ops();
    assert!(
        !d.tick(500, &f.index, "media", &f.bucket).unwrap(),
        "not quiet yet"
    );
    assert!(d.tick(1_200, &f.index, "media", &f.bucket).unwrap());
    assert!(
        !d.tick(5_000, &f.index, "media", &f.bucket).unwrap(),
        "nothing pending"
    );
    let end = f.bucket.ops();
    assert_eq!(end.puts - start.puts, 1);
    assert_eq!(end.class_b, start.class_b);
    let m = Manifest::decode(
        &f.bucket
            .get(&Manifest::object_key("media").unwrap())
            .unwrap(),
    );
    assert_eq!(m.unwrap().entries.len(), 50);
}

#[test]
fn debounce_max_wait_flushes_a_steady_trickle() {
    let d = Debouncer::new(1_000, 3_000);
    for t in (0..=2_500).step_by(500) {
        d.changed("media", t);
    }
    assert!(d.due(2_900).is_empty(), "never quiet, max wait not reached");
    assert_eq!(d.due(3_000), vec!["media".to_owned()]);
}
