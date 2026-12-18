//! B10-01: the generated repo is a valid cargo workspace and passes its own guards.
//! Its full `just ci` is #[ignore] (disk): `cargo test -p lilith-cli -- --ignored`.
mod common;
use common::*;
use std::path::Path;
use std::process::Command;

fn scaffold(t: &Path, plugins: &str) -> std::path::PathBuf {
    let dir = t.join("nocturne");
    let (code, v) = new_json(&dir, &["--plugins", plugins, "--targets", "web,desktop"]);
    assert_eq!(code, 0, "{v}");
    dir
}

#[test]
fn cargo_metadata_and_own_check_pass() {
    let t = tempfile::tempdir().expect("tempdir");
    for plugins in ["content,mail", ""] {
        let dir = scaffold(
            &t.path().join(if plugins.is_empty() { "a" } else { "b" }),
            plugins,
        );
        let meta = Command::new(env!("CARGO"))
            .args([
                "metadata",
                "--format-version",
                "1",
                "--no-deps",
                "--offline",
            ])
            .current_dir(&dir)
            .output()
            .expect("cargo metadata");
        assert!(
            meta.status.success(),
            "{}",
            String::from_utf8_lossy(&meta.stderr)
        );
        let v: serde_json::Value = serde_json::from_slice(&meta.stdout).expect("json");
        assert_eq!(v["packages"][0]["name"], "nocturne-server");
        let check = Command::new("bash")
            .arg("scripts/check.sh")
            .current_dir(&dir)
            .output()
            .expect("check.sh");
        let out = String::from_utf8_lossy(&check.stdout);
        assert!(check.status.success() && out.contains("check: ok"), "{out}");
    }
}

#[test]
fn own_check_catches_a_planted_secret_file() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = scaffold(t.path(), "content");
    std::fs::write(dir.join(".env"), "X=1\n").expect("plant");
    let check = Command::new("bash")
        .arg("scripts/check.sh")
        .current_dir(&dir)
        .output();
    assert!(!check.expect("check.sh").status.success());
}

#[test]
#[ignore = "full build of the generated repo; run once by hand (disk is tight)"]
fn generated_repo_passes_just_ci() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = scaffold(t.path(), "content,mail");
    // W3-01: the server links lilith live; this checkout's lock pins the same versions
    let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    std::fs::copy(lock, dir.join("Cargo.lock")).expect("lock");
    let ci = Command::new("just")
        .arg("ci")
        .env("CARGO_TARGET_DIR", t.path().join("target"))
        .current_dir(&dir)
        .status()
        .expect("just");
    assert!(ci.success());
}

/// REL-12: the faces have the same entry names here as in lilith; an absent face says SKIP
/// with its reason (exit 0), an unknown action is a usage error (exit 2). Needs `just`.
#[test]
fn faces_are_grouped_and_absent_ones_skip_with_a_reason() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("n");
    assert_eq!(new_json(&dir, &["--profile", "cli"]).0, 0);
    let just = |args: &[&str]| Command::new("just").args(args).current_dir(&dir).output();
    let Ok(list) = just(&["--list"]) else {
        eprintln!("SKIP: just not on PATH");
        return;
    };
    let list = String::from_utf8_lossy(&list.stdout).to_string();
    for g in ["splash", "portal", "admin", "installer", "docs", "kit"] {
        assert!(list.contains(&format!("[{g}]")), "no [{g}] group:\n{list}");
    }
    for args in [
        &["portal", "check"][..],
        &["kit", "test"],
        &["admin", "test"],
        &["docs", "check"],
        &["installer", "build"],
        &["splash", "check", "1"],
    ] {
        let o = just(args).expect("just");
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(o.status.success(), "{args:?}: {out}");
        assert!(
            out.contains("SKIP") && out.contains(": "),
            "{args:?}: {out}"
        );
    }
    let bad = just(&["docs", "nope"]).expect("just");
    assert_eq!(bad.status.code(), Some(2), "unknown action");
    let readme = std::fs::read_to_string(dir.join("README.md")).expect("readme");
    assert!(
        readme.contains("`just installer build <target>"),
        "{readme}"
    );
}
