//! DS-34 Janus: after an automatic rollback (a release failed health), `deploy back` goes to
//! the release live before the good one, never to the failed release (`failed` log lines).
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn lilith(dir: &Path, args: &[&str]) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(args)
        .arg("--json")
        .current_dir(dir)
        .output()
        .expect("run lilith");
    let v = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    (out.status.code().unwrap_or(-1), v)
}

fn current(root: &Path) -> String {
    let t = std::fs::read_link(root.join("current")).expect("current link");
    t.file_name().expect("name").to_string_lossy().into_owned()
}

/// A runnable binary named `app` (a copy of a system tool) in its own dir.
fn app(dir: &Path, from: &str) -> String {
    std::fs::create_dir_all(dir).expect("mkdir");
    let p = dir.join("app");
    std::fs::copy(from, &p).expect("copy tool");
    p.display().to_string()
}

#[test]
fn back_after_an_automatic_rollback_skips_the_failed_release() {
    let d = tempfile::tempdir().expect("tmp");
    let (root, dir) = (d.path().join("srv"), d.path());
    std::fs::create_dir(&root).expect("root");
    let r = root.display().to_string();
    let ship = |bin: &str, h: &str| {
        lilith(
            dir,
            &["deploy", "ship", "--root", &r, "--bin", bin, "--health", h],
        )
    };
    let (a, b, c) = (
        app(&dir.join("a"), "/bin/sleep"),
        app(&dir.join("b"), "/bin/true"),
        app(&dir.join("c"), "/bin/cat"),
    );
    let rel_a = ship(&a, "true").1["data"]["release"]
        .as_str()
        .expect("a")
        .to_string();
    let rel_b = ship(&b, "true").1["data"]["release"]
        .as_str()
        .expect("b")
        .to_string();
    assert_eq!(ship(&c, "exit 1").0, 5, "c fails health and goes back to b");
    assert_eq!(current(&root), rel_b);
    let (code, v) = lilith(dir, &["deploy", "back", "--root", &r]);
    assert_eq!(
        (code, current(&root)),
        (0, rel_a),
        "back skips the failed c: {v}"
    );
}
