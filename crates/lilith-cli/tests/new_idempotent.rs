//! B10-01: re-run writes nothing; a differing file is a conflict, never overwritten.
mod common;
use common::*;

#[test]
fn rerun_is_zero_writes() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    let (code, v) = new_json(
        &dir,
        &["--plugins", "content,mail", "--targets", "web,desktop"],
    );
    assert_eq!(code, 0, "{v}");
    assert!(names(&v, "created").contains(&"apps/desktop/README.md".into()));
    let before = snapshot(&dir);
    assert_eq!(before.len(), names(&v, "created").len());
    std::thread::sleep(std::time::Duration::from_millis(20));
    let (code, v) = new_json(
        &dir,
        &["--plugins", "content,mail", "--targets", "web,desktop"],
    );
    assert_eq!(code, 0, "{v}");
    assert!(names(&v, "created").is_empty() && names(&v, "conflict").is_empty());
    assert_eq!(names(&v, "unchanged").len(), before.len());
    assert_eq!(snapshot(&dir), before, "mtime or content changed on re-run");
}

#[test]
fn differing_file_is_conflict_not_overwritten() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    assert_eq!(new_json(&dir, &[]).0, 0);
    let mine = "# edited by hand\n";
    std::fs::write(dir.join("README.md"), mine).expect("edit");
    std::fs::remove_file(dir.join("ops/README.md")).expect("drop one");
    let (code, v) = new_json(&dir, &["--plugins", "content,roadmap"]);
    assert_eq!(code, 6, "conflict exits 6: {v}");
    let conflict = names(&v, "conflict");
    for f in ["README.md", "lilith.toml", "apps/server/Cargo.toml"] {
        assert!(conflict.contains(&f.to_string()), "{f} not in {conflict:?}");
    }
    assert_eq!(names(&v, "created"), vec!["ops/README.md".to_string()]);
    assert_eq!(
        std::fs::read_to_string(dir.join("README.md")).expect("read"),
        mine
    );
    let toml = std::fs::read_to_string(dir.join("lilith.toml")).expect("read");
    assert!(
        !toml.contains("roadmap"),
        "conflicting file was overwritten"
    );
}

#[cfg(unix)]
#[test]
fn symlinked_file_is_conflict() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let outside = t.path().join("outside.txt");
    std::fs::write(&outside, "keep\n").expect("write");
    std::os::unix::fs::symlink(&outside, dir.join("lilith.toml")).expect("symlink");
    let (code, v) = new_json(&dir, &[]);
    assert_eq!(code, 6, "{v}");
    assert!(names(&v, "conflict").contains(&"lilith.toml".into()));
    assert_eq!(std::fs::read_to_string(&outside).expect("read"), "keep\n");
}

#[test]
fn git_init_is_local_main_without_remote() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    let d = dir.to_str().expect("utf8");
    let out = lilith(&["new", "nocturne", "--dir", d, "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    if v["data"]["git"] != "initialized" {
        return; // git not installed on this host: nothing to assert
    }
    let git = |a: &[&str]| {
        let o = std::process::Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(a)
            .output();
        String::from_utf8_lossy(&o.expect("git").stdout)
            .trim()
            .to_string()
    };
    assert_eq!(git(&["symbolic-ref", "--short", "HEAD"]), "main");
    assert_eq!(git(&["remote"]), "");
    let again = lilith(&["new", "nocturne", "--dir", d, "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&again.stdout).expect("json");
    assert_eq!(v["data"]["git"], "existing");
}
