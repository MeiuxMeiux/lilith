//! Master key file: 0600, created once, never overwritten, fails closed when odd.

use std::os::unix::fs::PermissionsExt;

use crate::{MasterKey, VaultError, MASTER_FILE};

#[test]
fn created_0600_once_and_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(MASTER_FILE);
    let (a, created) = MasterKey::load_or_create(dir.path()).unwrap();
    assert!(created);
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let before = std::fs::read(&path).unwrap();
    let (b, created) = MasterKey::load_or_create(dir.path()).unwrap();
    assert!(!created);
    assert_eq!(std::fs::read(&path).unwrap(), before, "file untouched");
    assert_eq!(a.bytes(), b.bytes());
    assert_eq!(MasterKey::load(dir.path()).unwrap().bytes(), a.bytes());
}

#[test]
fn load_fails_closed_on_bad_files() {
    let dir = tempfile::tempdir().unwrap();
    assert!(
        matches!(MasterKey::load(dir.path()), Err(VaultError::Io(_))),
        "no create"
    );
    let path = dir.path().join(MASTER_FILE);
    std::fs::write(&path, [7u8; 31]).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let e = MasterKey::load_or_create(dir.path()).unwrap_err();
    assert!(matches!(e, VaultError::MasterFile(_, _)), "{e}");
    assert_eq!(std::fs::read(&path).unwrap().len(), 31, "short file kept");
    std::fs::write(&path, [7u8; 32]).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
    let e = MasterKey::load(dir.path()).unwrap_err();
    assert!(matches!(e, VaultError::MasterPerms(0o640)), "{e}");
    assert!(
        !e.to_string().contains(&dir.path().display().to_string()),
        "no host path"
    );
}

#[test]
fn symlinked_master_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("elsewhere");
    std::fs::write(&real, [1u8; 32]).unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::os::unix::fs::symlink(&real, dir.path().join(MASTER_FILE)).unwrap();
    let e = MasterKey::load_or_create(dir.path()).unwrap_err();
    assert!(
        matches!(e, VaultError::MasterFile(_, "not a regular file")),
        "{e}"
    );
}
