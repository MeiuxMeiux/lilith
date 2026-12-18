//! Quota is checked before store (nothing written when over); the API returns
//! content-addressed manifest keys, never a URL.
use crate::common;
use common::*;
use image::ImageFormat;
use lilith_media::{ingest, Limits, MediaError, Quota, MEDIA_CLASS};
use lilith_storage::{sha256_hex, LocalStore, ObjectStore};

#[test]
fn over_quota_is_typed_and_writes_nothing() {
    let dir = tempfile::tempdir().expect("tmp");
    let store = LocalStore::new(dir.path()).expect("store");
    let src = bytes(&gradient(1000, 400), ImageFormat::Png);
    let quota = Quota {
        used: 900,
        limit: 1000,
    };
    match ingest(&store, &src, quota, &Limits::default()) {
        Err(MediaError::OverQuota { used, need, limit }) => {
            assert_eq!((used, limit), (900, 1000));
            assert!(need > 100);
        }
        other => panic!("expected OverQuota, got {other:?}"),
    }
    assert!(files(dir.path()).is_empty(), "nothing may be written");
    assert_eq!(store.ops().puts, 0);
}

#[test]
fn under_quota_stores_content_addressed_keys_only() {
    let dir = tempfile::tempdir().expect("tmp");
    let store = LocalStore::new(dir.path()).expect("store");
    let src = bytes(&gradient(1000, 400), ImageFormat::Png);
    let got = ingest(
        &store,
        &src,
        Quota {
            used: 0,
            limit: 50_000_000,
        },
        &Limits::default(),
    )
    .expect("ingest");
    let all: Vec<_> = std::iter::once(&got.original)
        .chain(&got.variants)
        .collect();
    assert_eq!(all.len(), 3);
    assert_eq!(got.charged, all.iter().map(|s| s.bytes).sum::<u64>());
    assert_eq!(files(dir.path()).len(), 3);
    for s in &all {
        let data = store.get(&s.key).expect("get");
        let hex = sha256_hex(&data);
        let want = format!("{MEDIA_CLASS}/sha256/{}/{hex}", &hex[..2]);
        assert_eq!(s.key.as_str(), want);
    }
    let shown = format!("{got:?}");
    assert!(!shown.contains("://") && !shown.contains("http"), "{shown}");
    // Same bytes again: same keys, no new objects.
    let again = ingest(
        &store,
        &src,
        Quota {
            used: 0,
            limit: 50_000_000,
        },
        &Limits::default(),
    )
    .expect("again");
    assert_eq!(again.original.key, got.original.key);
    assert_eq!(files(dir.path()).len(), 3);
}
