//! B10-10a: `lilith dev` refuses production data dirs (marker file, configured data dir,
//! overlap) with exit 5 and leaves them byte-for-byte untouched. Temp dirs only; no
//! child process is ever started (refusals and --dry-run return before spawning).
mod common;
use common::snapshot;
use std::path::Path;
use std::process::{Command, Output};

fn dev(cwd: &Path, args: &[&str]) -> (Output, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .arg("dev")
        .args(args)
        .arg("--json")
        .current_dir(cwd)
        .output()
        .expect("run lilith dev");
    let v = serde_json::from_slice(&out.stdout).unwrap_or(serde_json::Value::Null);
    (out, v)
}

fn mtime(p: &Path) -> std::time::SystemTime {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .expect("mtime")
}

fn assert_refused(out: &Output, v: &serde_json::Value) {
    assert_eq!(out.status.code(), Some(5), "{v}");
    assert_eq!(v["error"]["code"], "guard");
    assert_eq!(v["schema"], "lilith.cli/dev@1");
}

#[test]
fn refuses_a_dir_holding_the_production_marker_and_never_touches_it() {
    let t = tempfile::tempdir().expect("tempdir");
    let prod = t.path().join("live");
    std::fs::create_dir(&prod).expect("mkdir");
    std::fs::write(prod.join(".lilith-production"), "").expect("marker");
    std::fs::write(prod.join("rows.txt"), "rows").expect("fixture");
    let (before, m0) = (snapshot(&prod), mtime(&prod));
    let d = prod.to_str().expect("utf8");
    for dir in [d.to_string(), format!("{d}/sub")] {
        let (out, v) = dev(t.path(), &["--dir", &dir]);
        assert_refused(&out, &v);
    }
    assert_eq!(snapshot(&prod), before);
    assert_eq!(mtime(&prod), m0);
    assert!(!prod.join("sub").exists());
}

#[test]
fn refuses_the_configured_production_data_dir_and_overlaps() {
    let t = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        t.path().join("lilith.toml"),
        "name = \"Nocturne\"\ndata_dir = \"data\"\n",
    )
    .expect("config");
    let data = t.path().join("data");
    std::fs::create_dir(&data).expect("mkdir");
    std::fs::write(data.join("rows.txt"), "rows").expect("fixture");
    let (before, m0) = (snapshot(t.path()), mtime(&data));
    for dir in ["data", "./data/../data", "data/dev", "."] {
        let (out, v) = dev(t.path(), &["--dir", dir]);
        assert_refused(&out, &v);
    }
    let cfg = t.path().join("lilith.toml");
    let (out, v) = dev(
        Path::new("/"),
        &[
            "--config",
            cfg.to_str().expect("utf8"),
            "--dir",
            data.to_str().expect("utf8"),
        ],
    );
    assert_refused(&out, &v);
    assert_eq!(snapshot(t.path()), before);
    assert_eq!(mtime(&data), m0);
}

#[test]
fn unreadable_config_refuses_rather_than_guessing() {
    let t = tempfile::tempdir().expect("tempdir");
    std::fs::write(t.path().join("lilith.toml"), "not = [valid").expect("config");
    let (out, v) = dev(t.path(), &["--dry-run"]);
    assert_refused(&out, &v);
    assert!(!t.path().join(".lilith-dev").exists());
}

#[test]
fn dry_run_plans_server_and_ui_creates_nothing_and_defers_desktop() {
    let t = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        t.path().join("lilith.toml"),
        "name = \"Nocturne\"\ndata_dir = \"data\"\n",
    )
    .expect("config");
    let before = snapshot(t.path());
    let (out, v) = dev(t.path(), &["--dry-run"]);
    assert_eq!(out.status.code(), Some(0), "{v}");
    let names: Vec<&str> = v["data"]["plan"]
        .as_array()
        .expect("plan")
        .iter()
        .filter_map(|p| p["name"].as_str())
        .collect();
    assert_eq!(names, ["server", "ui"]);
    assert!(v["data"]["dir"]
        .as_str()
        .is_some_and(|d| d.ends_with(".lilith-dev")));
    assert_eq!(v["data"]["desktop"], "desktop window: needs B10-03");
    assert_eq!(snapshot(t.path()), before);
    assert!(!t.path().join(".lilith-dev").exists() && !t.path().join("data").exists());
}

#[test]
fn bad_flags_are_usage_errors() {
    let t = tempfile::tempdir().expect("tempdir");
    for args in [&["--bogus"][..], &["--dir"][..]] {
        let (out, v) = dev(t.path(), args);
        assert_eq!(out.status.code(), Some(2), "{v}");
        assert_eq!(v["error"]["code"], "usage");
    }
}
