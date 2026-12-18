//! X12-04: `lilith cards check|status|new` on temp fixture repos only. Overlap in one wave
//! fails, a cycle fails, a clean plan passes, status output equals scripts/status.sh on the
//! same fixture, and `new` appends a skeleton (refusals write nothing).

#[path = "cards_kit/mod.rs"]
mod kit;

use kit::{git, json, kinds, lilith, repo, CLEAN};
use std::path::Path;
use std::process::Command;

#[test]
fn clean_plan_passes() {
    let t = repo(CLEAN);
    let (code, v) = json(t.path(), &["cards", "check"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["data"]["cards"], 5);
    assert_eq!(kinds(&v), Vec::<String>::new());
}

#[test]
fn overlapping_paths_in_one_wave_fail() {
    let bad = CLEAN.replace(
        "Paths: scripts/, crates/ab/",
        "Paths: scripts/, crates/a/src/",
    );
    let t = repo(&bad);
    let (code, v) = json(t.path(), &["cards", "check"]);
    assert_eq!(code, 5, "{v}");
    assert_eq!(v["error"]["code"], "guard");
    assert_eq!(kinds(&v), ["overlap"]);
    assert_eq!(
        v["data"]["findings"][0]["cards"],
        serde_json::json!(["Q0-01", "Q0-02"])
    );
}

#[test]
fn dependency_cycle_fails() {
    let bad = CLEAN.replace(
        "Depends: Q0-01 | Paths: crates/store/",
        "Depends: K1-03 | Paths: crates/store/",
    );
    let t = repo(&bad);
    let (code, v) = json(t.path(), &["cards", "check"]);
    assert_eq!(code, 5, "{v}");
    assert_eq!(kinds(&v), ["cycle"]);
    let d = v["data"]["findings"][0]["detail"].as_str().expect("detail");
    assert!(d.contains("K1-02") && d.contains("K1-03"), "{d}");
}

#[test]
fn status_matches_status_sh() {
    let t = repo(CLEAN);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::create_dir_all(t.path().join("scripts")).expect("scripts");
    std::fs::copy(
        root.join("scripts/status.sh"),
        t.path().join("scripts/status.sh"),
    )
    .expect("copy");
    git(t.path(), &["init", "-q"]);
    git(t.path(), &["add", "docs", "scripts"]);
    git(t.path(), &["commit", "-qm", "Q0-01: workspace"]);
    git(
        t.path(),
        &[
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "K1-02: store [skip ci]",
        ],
    );
    git(
        t.path(),
        &["commit", "-q", "--allow-empty", "-m", "fix K1-03 later"],
    );
    let script = Command::new("bash")
        .arg(t.path().join("scripts/status.sh"))
        .output()
        .expect("status.sh");
    assert!(script.status.success());
    let (code, ours) = lilith(t.path(), &["cards", "status"]);
    assert_eq!(code, 0);
    assert_eq!(ours, String::from_utf8_lossy(&script.stdout));
    let (_, v) = json(t.path(), &["cards", "status"]);
    assert_eq!(
        (v["data"]["done"].as_u64(), v["data"]["total"].as_u64()),
        (Some(2), Some(5))
    );
    assert_eq!(v["data"]["waves"][1]["done"], 1);
}

#[test]
fn new_appends_a_skeleton_and_refusals_write_nothing() {
    let t = repo(CLEAN);
    let file = t.path().join("docs/CARDS.md");
    let (code, _) = lilith(
        t.path(),
        &["cards", "new", "Q0-03", "Lint", "--paths", "lint/"],
    );
    assert_eq!(code, 0);
    let text = std::fs::read_to_string(&file).expect("read");
    assert!(text.contains("## Wave 0: foundations (3)"), "{text}");
    let at = text
        .find("### Q0-03 Lint\nWave 0 | Depends: none | Paths: lint/\nGoal: TODO\nAccept: TODO\n");
    assert!(
        at.is_some_and(|i| i < text.find("## Wave 1").expect("wave 1")),
        "{text}"
    );
    assert_eq!(json(t.path(), &["cards", "check"]).0, 0);
    let (dup, _) = lilith(t.path(), &["cards", "new", "Q0-03", "Again"]);
    assert_eq!(dup, 6);
    let (clash, _) = lilith(
        t.path(),
        &["cards", "new", "K1-04", "Clash", "--paths", "crates/a/src/"],
    );
    assert_eq!(clash, 5);
    let (nowave, _) = lilith(t.path(), &["cards", "new", "Z9-01", "Far"]);
    assert_eq!(nowave, 2);
    assert_eq!(std::fs::read_to_string(&file).expect("read"), text);
}
