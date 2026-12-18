//! W8-01: preflight catches a half-done switch and a binary it cannot fetch.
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

#[test]
fn preflight_catches_a_half_done_switch_and_a_missing_binary() {
    let d = tempfile::tempdir().expect("tmp");
    let r = d.path().display().to_string();
    std::os::unix::fs::symlink("releases/x", d.path().join("current.lilith-tmp")).expect("link");
    let (code, v) = lilith(
        d.path(),
        &[
            "deploy",
            "preflight",
            "--root",
            &r,
            "--bin",
            "/nonexistent/app",
        ],
    );
    assert_eq!(code, 5, "{v}");
    let fails: Vec<&str> = v["data"]["checks"]
        .as_array()
        .expect("checks")
        .iter()
        .filter(|c| c["status"] == "fail")
        .filter_map(|c| c["id"].as_str())
        .collect();
    assert_eq!(fails, ["fetch", "leftover"], "{v}");
}
