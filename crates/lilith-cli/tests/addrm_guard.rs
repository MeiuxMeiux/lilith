//! B10-02 guards: malformed, shapeless, interrupted or git-dirty lilith.toml = exit 5
//! with every file untouched.
mod common;
use common::{lilith, new_json, snapshot};
use serde_json::Value;
use std::fs;
use std::path::Path;

fn run(verb: &str, id: &str, dir: &Path) -> (i32, Value) {
    let d = dir.to_str().expect("utf8 temp path");
    let out = lilith(&[verb, id, "--dir", d, "--json"]);
    let v: Value = serde_json::from_slice(&out.stdout).expect("json envelope");
    (out.status.code().unwrap_or(-1), v)
}

fn product(t: &Path) -> std::path::PathBuf {
    let n = t.join("n");
    let (code, _) = new_json(&n, &["--plugins", "mail"]);
    assert_eq!(code, 0);
    n
}

fn read(n: &Path, rel: &str) -> String {
    fs::read_to_string(n.join(rel)).expect("read")
}

#[test]
fn malformed_or_dirty_manifest_is_guard_and_untouched() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = product(t.path());
    fs::write(n.join("lilith.toml"), "[product\nplugins = [\n").expect("break");
    let before = snapshot(&n);
    let (code, v) = run("add", "content", &n);
    assert_eq!(code, 5, "{v}");
    assert_eq!(v["error"]["code"], "guard");
    assert_eq!(snapshot(&n), before, "malformed: nothing written");

    fs::write(n.join("lilith.toml"), "[product]\nname = \"nocturne\"\n").expect("no list");
    assert_eq!(run("add", "content", &n).0, 5, "no plugins list");
    fs::write(n.join("lilith.toml.lilith-tmp"), "half").expect("tmp");
    let before = snapshot(&n);
    let (code, v) = run("remove", "mail", &n);
    assert_eq!(code, 5);
    assert!(v["error"]["message"]
        .as_str()
        .is_some_and(|s| s.contains("interrupted")));
    assert_eq!(snapshot(&n), before, "dirty: nothing written");
}

#[test]
fn git_dirty_manifest_is_guard() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = product(t.path());
    let git = |a: &[&str]| {
        std::process::Command::new("git")
            .args([
                "-c",
                "user.name=nocturne",
                "-c",
                "user.email=dev@nocturne.example",
            ])
            .arg("-C")
            .arg(&n)
            .args(a)
            .output()
            .is_ok_and(|o| o.status.success())
    };
    if !(git(&["init", "-q"]) && git(&["add", "."]) && git(&["commit", "-qm", "init"])) {
        return eprintln!("git unavailable; skipped");
    }
    fs::write(
        n.join("lilith.toml"),
        read(&n, "lilith.toml") + "# local edit\n",
    )
    .expect("edit");
    let before = snapshot(&n);
    let (code, v) = run("add", "content", &n);
    assert_eq!(code, 5, "{v}");
    assert!(v["error"]["message"]
        .as_str()
        .is_some_and(|s| s.contains("uncommitted")));
    assert_eq!(snapshot(&n), before);
    assert!(git(&["commit", "-qam", "edit"]));
    assert_eq!(run("add", "content", &n).0, 0, "clean after commit");
}
