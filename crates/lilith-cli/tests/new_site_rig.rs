//! A plain `lilith new --profile site` (no kit) ships the UI test rig: ops/just/uitest.just
//! (`just ui-sweep`, `just lighthouse`), scripts/uitest and scripts/lighthouse; a re-run writes
//! nothing; an edited rig file is a conflict, never overwritten; a profile without a site gets
//! no rig. The pre-commit hook runs oss-guard only for a repo that opts in as public.
mod common;
use common::*;
use std::path::Path;

const RIG: &[&str] = &[
    "ops/just/uitest.just",
    "scripts/uitest/package.json",
    "scripts/uitest/fixture.sh",
    "scripts/uitest/matrix.mjs",
    "scripts/lighthouse/run.sh",
    "scripts/lighthouse/lh.mjs",
    "scripts/lighthouse/budget.json",
];

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[test]
fn site_profile_ships_the_rig_and_reruns_clean() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    let (code, v) = new_json(&dir, &["--profile", "site"]);
    assert_eq!(code, 0, "{v}");
    let created = names(&v, "created");
    for f in RIG {
        assert!(created.contains(&f.to_string()), "{f} not created");
    }
    let ui = read(&dir, "ops/just/uitest.just");
    assert!(ui.contains("\nui-sweep *args:") && ui.contains("\nlighthouse *args:"));
    assert!(read(&dir, "justfile").contains("import? 'ops/just/uitest.just'"));
    let pkg = read(&dir, "scripts/uitest/package.json");
    assert!(
        pkg.contains("\"nocturne-uitest\"") && !pkg.contains("{{"),
        "{pkg}"
    );
    use std::os::unix::fs::PermissionsExt;
    let m = std::fs::metadata(dir.join("scripts/lighthouse/run.sh"));
    assert!(m.expect("run.sh").permissions().mode() & 0o111 != 0);

    let (code, v) = new_json(&dir, &["--profile", "site"]);
    assert_eq!(code, 0, "{v}");
    assert!(names(&v, "created").is_empty(), "re-run created: {v}");
}

#[test]
fn an_edited_rig_file_is_a_conflict_never_overwritten() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    assert_eq!(new_json(&dir, &["--profile", "site"]).0, 0);
    let p = dir.join("scripts/lighthouse/budget.json");
    std::fs::write(&p, "{\"mine\":1}\n").expect("edit");
    let (code, v) = new_json(&dir, &["--profile", "site"]);
    assert_ne!(code, 0, "{v}");
    let conflict = names(&v, "conflict");
    assert!(
        conflict.contains(&"scripts/lighthouse/budget.json".into()),
        "{v}"
    );
    assert_eq!(std::fs::read_to_string(&p).expect("kept"), "{\"mine\":1}\n");
}

#[test]
fn no_site_no_rig_and_oss_guard_is_opt_in() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    let (code, v) = new_json(&dir, &["--profile", "server"]);
    assert_eq!(code, 0, "{v}");
    assert!(!dir.join("ops/just/uitest.just").exists());
    assert!(!dir.join("scripts/uitest").exists());
    let hook = read(&dir, ".githooks/pre-commit");
    let line = hook
        .lines()
        .find(|l| l.contains("oss-guard scan"))
        .expect("oss line");
    assert!(
        line.contains("-e .githooks/public"),
        "oss-guard must be opt-in: {line}"
    );
}
