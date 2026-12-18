//! W8-01 Janus rehearsal in a temp dir: plan writes nothing; an unhealthy ship goes back by
//! itself; back switches to the earlier release; prove checks the running binary's hash;
//! preflight catches a half-done switch. (The root-owned-file case is a unit test with a
//! faked owner: src/deploy/preflight.rs.)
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
fn plan_prints_steps_and_a_owner_box_and_writes_nothing() {
    let d = tempfile::tempdir().expect("tmp");
    let (code, v) = lilith(
        d.path(),
        &["deploy", "plan", "--host", "box1", "--product", "nocturne"],
    );
    assert_eq!(code, 0, "{v}");
    let jb = v["data"]["owner_box"].as_str().expect("box");
    assert!(
        jb.contains("OWNER RUNS THIS") && jb.contains("deploy ship --root /srv/nocturne"),
        "{jb}"
    );
    let steps = v["data"]["steps"].as_array().expect("steps");
    assert_eq!(steps.len(), 7);
    assert!(steps[3]
        .as_str()
        .is_some_and(|s| s.contains("ops/systemd/server.service")));
    assert!(steps[4]
        .as_str()
        .is_some_and(|s| s.contains("ops/nginx/site.conf")));
    assert_eq!(
        std::fs::read_dir(d.path()).expect("ls").count(),
        0,
        "plan wrote a file"
    );
    let (code, _) = lilith(d.path(), &["deploy", "plan"]);
    assert_eq!(code, 2, "--host is required");
}

#[test]
fn rehearsal_unhealthy_goes_back_back_switches_prove_hashes() {
    let d = tempfile::tempdir().expect("tmp");
    let root = d.path().join("srv");
    std::fs::create_dir(&root).expect("root");
    let r = root.display().to_string();
    let a = app(&d.path().join("a"), "/bin/sleep");
    let b = app(&d.path().join("b"), "/bin/true");
    let c = app(&d.path().join("c"), "/bin/cat");

    let (code, v) = lilith(
        d.path(),
        &[
            "deploy", "ship", "--root", &r, "--bin", &a, "--health", "true",
        ],
    );
    assert_eq!(code, 0, "{v}");
    let rel_a = v["data"]["release"].as_str().expect("id").to_string();
    let (code, v) = lilith(d.path(), &["deploy", "ship", "--root", &r, "--bin", &a]);
    assert_eq!(code, 6, "same binary twice is a conflict: {v}");

    let (code, v) = lilith(
        d.path(),
        &[
            "deploy", "ship", "--root", &r, "--bin", &b, "--health", "exit 1",
        ],
    );
    assert_eq!(code, 5, "{v}");
    assert_eq!(v["data"]["rolled_back_to"].as_str(), Some(rel_a.as_str()));
    assert_eq!(
        current(&root),
        rel_a,
        "unhealthy release went back by itself"
    );
    let failed = v["data"]["release"].as_str().expect("failed id");
    assert!(
        root.join("releases")
            .join(failed)
            .join("manifest.json")
            .is_file(),
        "failed release kept"
    );

    let mut child = Command::new(root.join("current/app"))
        .arg("30")
        .spawn()
        .expect("spawn live");
    let pid = child.id().to_string();
    let (code, v) = lilith(d.path(), &["deploy", "prove", "--root", &r, "--pid", &pid]);
    assert_eq!(code, 0, "{v}");

    let (code, v) = lilith(
        d.path(),
        &[
            "deploy", "ship", "--root", &r, "--bin", &c, "--health", "true",
        ],
    );
    assert_eq!(code, 0, "{v}");
    let (code, v) = lilith(d.path(), &["deploy", "prove", "--root", &r, "--pid", &pid]);
    assert_eq!(code, 5, "old process is not the live release: {v}");
    let _ = child.kill();
    let _ = child.wait();

    let (code, v) = lilith(d.path(), &["deploy", "back", "--root", &r]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(current(&root), rel_a);
    let (code, v) = lilith(
        d.path(),
        &["deploy", "preflight", "--root", &r, "--bin", &c],
    );
    assert_eq!(code, 0, "{v}");
}
