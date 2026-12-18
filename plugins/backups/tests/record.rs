//! The run row records size and sha256 of exactly the object that was uploaded.

use crate::common;

use common::{bucket, last_run, Fixture};
use lilith_storage::{sha256_hex, ObjectKey, ObjectStore};

#[test]
fn row_matches_uploaded_object() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    fx.insert(50);
    let objects = bucket(dir.path());
    let run = fx.runner(objects.clone()).run("manual").unwrap();

    let (status, sha, key, size) = last_run(&fx.store);
    assert_eq!(status, "ok");
    let key = key.expect("object key recorded");
    assert_eq!(key, run.object_key);
    assert!(key.starts_with("db/") && key.ends_with(".zst.age"), "{key}");

    let uploaded = objects.get(&ObjectKey::parse(&key).unwrap()).unwrap();
    assert_eq!(sha.as_deref(), Some(sha256_hex(&uploaded).as_str()));
    assert_eq!(size, Some(i64::try_from(uploaded.len()).unwrap()));
    assert!(
        uploaded.starts_with(b"age-encryption.org/v1"),
        "ciphertext, not plaintext"
    );
}
