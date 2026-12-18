//! UPD-STAGE: `stage` writes a NEW file via a per-attempt `.part` + hard link.
//! Happy path leaves no `.part`; a crash mid-write (simulated by a stray `.part`) blocks
//! nothing; an existing final file is never replaced or deleted. Temp dirs only.
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use lilith_update::stage;

fn scratch(tag: &str) -> PathBuf {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("stage-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

#[test]
fn happy_path_writes_the_final_file_and_no_part() {
    let dir = scratch("happy").join("v1.2.0");
    let path = stage(&dir, "nocturne.AppImage", b"bytes").unwrap();
    assert_eq!(path, dir.join("nocturne.AppImage"));
    assert_eq!(std::fs::read(&path).unwrap(), b"bytes");
    assert_eq!(names(&dir), ["nocturne.AppImage"], "no .part left");
}

#[test]
fn interrupted_write_leaves_only_a_stray_part_that_blocks_nothing() {
    let dir = scratch("crash");
    // a crash after the .part write, before the link: only the .part exists
    let stray = dir.join(".nocturne.AppImage.1.part");
    std::fs::write(&stray, b"half").unwrap();
    assert!(!dir.join("nocturne.AppImage").exists(), "no partial final");
    let path = stage(&dir, "nocturne.AppImage", b"whole").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"whole");
    assert_eq!(
        std::fs::read(&stray).unwrap(),
        b"half",
        "stray kept, not ours"
    );
    assert_eq!(
        names(&dir),
        [".nocturne.AppImage.1.part", "nocturne.AppImage"]
    );
}

#[test]
fn existing_final_file_is_untouched() {
    let dir = scratch("exists");
    let path = dir.join("nocturne.AppImage");
    std::fs::write(&path, b"original").unwrap();
    let err = stage(&dir, "nocturne.AppImage", b"newer").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::AlreadyExists, "{err}");
    assert!(err.to_string().contains("nocturne.AppImage"), "{err}");
    assert_eq!(std::fs::read(&path).unwrap(), b"original", "not replaced");
    assert_eq!(names(&dir), ["nocturne.AppImage"], "our .part removed");
}

#[test]
fn non_plain_names_are_refused_before_any_write() {
    let dir = scratch("names");
    for bad in ["", "..", "a/b", "a\\b"] {
        let err = stage(&dir, bad, b"x").unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidInput, "{bad:?}");
    }
    assert!(names(&dir).is_empty());
}
