//! DOGFOOD-11: a fresh data dir is born 0700; an existing loose one is never chmodded.
use super::*;
use std::os::unix::fs::PermissionsExt;

fn mode(p: &Path) -> u32 {
    fs::metadata(p).unwrap().permissions().mode() & 0o777
}

#[test]
fn fresh_data_dir_and_subdirs_are_0700() {
    let t = tempfile::tempdir().unwrap();
    let d = DataDir::new(t.path().join("product").join("data"));
    let made = d.ensure().unwrap();
    assert_eq!(made.len(), SUBDIRS.len() + 1);
    assert_eq!(mode(d.root()), 0o700, "root");
    for s in SUBDIRS {
        assert_eq!(mode(&d.root().join(s)), 0o700, "{s}");
    }
}

#[test]
fn existing_loose_root_is_left_untouched() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("data");
    fs::create_dir(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(root.join("keep.txt"), "x").unwrap();
    let made = DataDir::new(&root).ensure().unwrap();
    assert_eq!(made.len(), SUBDIRS.len(), "root not re-made");
    assert_eq!(mode(&root), 0o755, "existing dir never chmodded");
    assert_eq!(fs::read_to_string(root.join("keep.txt")).unwrap(), "x");
    assert_eq!(mode(&root.join("db")), 0o700, "new subdir still private");
}
