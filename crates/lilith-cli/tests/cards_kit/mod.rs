//! Fixture repo + runner for tests/cards.rs (temp dirs only).
use serde_json::Value;
use std::path::Path;
use std::process::Command;

pub const CLEAN: &str = "# Nocturne cards\n\n## Wave 0: foundations (2)\n\n\
### Q0-01 Workspace\nWave 0 | Depends: none | Paths: Cargo.toml, crates/a/\nGoal: g.\nAccept: a.\n\n\
### Q0-02 Guards\nWave 0 | Depends: none | Paths: scripts/, crates/ab/\nGoal: g.\nAccept: a.\n\n\
## Wave 1: kernel (3)\n\n\
### K1-01 Config\nWave 1 | Depends: all of wave 0 | Paths: crates/a/src/config/\nGoal: g.\nAccept: a.\n\n\
### K1-02 Store\nWave 1 | Depends: Q0-01 | Paths: crates/store/\nGoal: g.\nAccept: a.\n\n\
### K1-03 Migrate\nWave 1 | Depends: K1-02 | Paths: crates/store/src/migrate/\nGoal: g.\nAccept: a.\n";

pub fn repo(cards: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(tmp.path().join("docs")).expect("docs");
    std::fs::write(tmp.path().join("docs/CARDS.md"), cards).expect("cards");
    tmp
}

pub fn lilith(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(args)
        .args(["--dir", dir.to_str().expect("utf8")])
        .output()
        .expect("run lilith");
    let code = out.status.code().unwrap_or(-1);
    (code, String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn json(dir: &Path, args: &[&str]) -> (i32, Value) {
    let mut a = args.to_vec();
    a.push("--json");
    let (code, out) = lilith(dir, &a);
    (code, serde_json::from_str(&out).expect("json envelope"))
}

pub fn kinds(v: &Value) -> Vec<String> {
    let f = v["data"]["findings"].as_array().expect("findings");
    f.iter()
        .map(|x| x["kind"].as_str().unwrap_or("").into())
        .collect()
}

pub fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=Nocturne",
            "-c",
            "user.email=dev@nocturne.test",
        ])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .status()
        .expect("git");
    assert!(ok.success(), "git {args:?}");
}
