//! Contract tests for the local adapter (temp dirs only).

use crate::local::sign;
use crate::{LocalStore, ObjectKey, ObjectStore, PutOutcome, SigningKey, StorageError};

fn store() -> (tempfile::TempDir, LocalStore) {
    let dir = tempfile::tempdir().expect("tempdir");
    let s = LocalStore::new(dir.path()).expect("store");
    (dir, s)
}

fn k(s: &str) -> ObjectKey {
    ObjectKey::parse(s).expect("valid key")
}

fn sk() -> SigningKey {
    SigningKey::new(vec![7u8; 32]).expect("key")
}

#[test]
fn put_get_head_delete_roundtrip() {
    let (_d, s) = store();
    let key = k("media/nocturne/cover.webp");
    assert_eq!(s.head(&key).unwrap(), None);
    assert_eq!(s.put(&key, b"night").unwrap(), PutOutcome::Written);
    assert_eq!(s.get(&key).unwrap(), b"night");
    assert_eq!(s.head(&key).unwrap().unwrap().size, 5);
    assert!(s.delete(&key).unwrap());
    assert!(!s.delete(&key).unwrap());
    assert!(matches!(s.get(&key), Err(StorageError::NotFound(_))));
    assert!(
        s.root().join("media/nocturne").is_dir(),
        "directories are never deleted"
    );
}

#[test]
fn identical_bytes_make_one_object_and_repeat_is_a_head() {
    let (d, s) = store();
    let (k1, o1) = s.put_content("media", b"same bytes").unwrap();
    let (k2, o2) = s.put_content("media", b"same bytes").unwrap();
    assert_eq!(k1, k2);
    assert_eq!((o1, o2), (PutOutcome::Written, PutOutcome::AlreadyPresent));
    let c = s.ops();
    assert_eq!((c.puts, c.heads, c.class_a, c.class_b), (1, 2, 1, 2));
    let shard = d.path().join(k1.as_str()).parent().unwrap().to_path_buf();
    assert_eq!(
        std::fs::read_dir(shard).unwrap().count(),
        1,
        "one object, no temp left"
    );
    assert!(k1.as_str().starts_with("media/sha256/"));
}

#[test]
fn ops_counted_per_class() {
    let (_d, s) = store();
    let key = k("dl/a.bin");
    s.put(&key, b"x").unwrap();
    s.get(&key).unwrap();
    s.head(&key).unwrap();
    s.sign_url(&key, 0, 60, &sk()).unwrap();
    s.delete(&key).unwrap();
    let c = s.ops();
    assert_eq!((c.class_a, c.class_b), (3, 2));
    assert_eq!(
        (c.puts, c.gets, c.heads, c.deletes, c.signs),
        (1, 1, 1, 1, 1)
    );
}

#[test]
fn traversal_and_absolute_keys_rejected() {
    for bad in [
        "../x",
        "a/../../x",
        "/etc/x",
        "a//b",
        "./a",
        "a/.hidden",
        "A/b",
        "c:\\x",
        "",
    ] {
        let e = ObjectKey::parse(bad).unwrap_err();
        assert!(matches!(e, StorageError::InvalidKey { .. }), "{bad}: {e}");
    }
    assert!(ObjectKey::content("../up", b"x").is_err());
}

#[cfg(unix)]
#[test]
fn symlink_escaping_root_rejected() {
    let (d, s) = store();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), d.path().join("evil")).unwrap();
    let key = k("evil/x.bin");
    assert!(matches!(s.put(&key, b"x"), Err(StorageError::Escape(_))));
    assert!(matches!(s.get(&key), Err(StorageError::Escape(_))));
    assert!(matches!(s.head(&key), Err(StorageError::Escape(_))));
    assert!(matches!(s.delete(&key), Err(StorageError::Escape(_))));
    assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
    // A symlink that stays inside the root is fine.
    std::fs::create_dir(d.path().join("real")).unwrap();
    std::os::unix::fs::symlink(d.path().join("real"), d.path().join("alias")).unwrap();
    s.put(&k("alias/ok.bin"), b"ok").unwrap();
    assert_eq!(std::fs::read(d.path().join("real/ok.bin")).unwrap(), b"ok");
}

#[test]
fn sign_url_is_hmac_signed_and_expires() {
    let (_d, s) = store();
    let key = k("private/report.pdf");
    let url = s.sign_url(&key, 1_000, 300, &sk()).unwrap();
    assert!(
        url.starts_with("/_storage/private/report.pdf?exp=1300&sig="),
        "{url}"
    );
    let sig = url.rsplit("sig=").next().unwrap();
    assert_eq!(sig.len(), 64);
    sign::verify(&key, 1300, sig, 1_299, &sk()).unwrap();
    assert!(matches!(
        sign::verify(&key, 1300, sig, 1_300, &sk()),
        Err(StorageError::Expired)
    ));
    let tampered = [(k("private/other.pdf"), 1300), (key.clone(), 9_999)];
    for (kk, exp) in tampered {
        let r = sign::verify(&kk, exp, sig, 0, &sk());
        assert!(matches!(r, Err(StorageError::BadSignature)));
    }
    let other = SigningKey::new(vec![8u8; 32]).unwrap();
    assert!(matches!(
        sign::verify(&key, 1300, sig, 0, &other),
        Err(StorageError::BadSignature)
    ));
    assert!(matches!(
        SigningKey::new(vec![1; 8]),
        Err(StorageError::WeakSigningKey)
    ));
    assert_eq!(format!("{:?}", sk()), "SigningKey(<redacted>)");
}

#[test]
fn root_must_exist() {
    let (d, _s) = store();
    assert!(matches!(
        LocalStore::new(d.path().join("missing")),
        Err(StorageError::BadRoot(_))
    ));
}
