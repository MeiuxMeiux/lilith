//! Local storage: content-addressed, never replaces, refuses drifted bytes and names
//! that are not a sha256, and an existing stored file is kept untouched.

use lilith_plugin_releases::files::hash_file;
use lilith_plugin_releases::LocalFiles;

#[test]
fn add_is_content_addressed_and_never_replaces() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("nocturne.deb");
    std::fs::write(&src, b"deb bytes").unwrap();
    let files = LocalFiles::new(dir.path().join("store"));
    let (sum, size) = files.add(&src).unwrap();
    assert_eq!((sum.clone(), size), hash_file(&src).unwrap());
    assert_eq!(files.read(&sum).unwrap(), b"deb bytes");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let m = std::fs::metadata(dir.path().join("store")).unwrap();
        assert_eq!(m.permissions().mode() & 0o777, 0o700);
    }
    let stored = files.path(&sum).unwrap();
    let before = std::fs::metadata(&stored).unwrap().modified().unwrap();
    assert_eq!(files.add(&src).unwrap().0, sum, "same bytes, same name");
    assert_eq!(
        std::fs::metadata(&stored).unwrap().modified().unwrap(),
        before
    );
    assert!(files.path("../etc/passwd").is_none());
    assert!(files.read(&"A".repeat(64)).is_none());
    assert!(files.read(&"c".repeat(64)).is_none(), "absent");
}

#[test]
fn drifted_bytes_are_never_served() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("a");
    std::fs::write(&src, b"original").unwrap();
    let files = LocalFiles::new(dir.path().join("store"));
    let (sum, _) = files.add(&src).unwrap();
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(files.path(&sum).unwrap())
        .unwrap();
    std::io::Write::write_all(&mut f, b" tampered").unwrap();
    assert!(files.read(&sum).is_none());
}
