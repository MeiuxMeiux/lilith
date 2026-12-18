//! REL-05: every `lilith new` product is hive-ready without installing anything. The jiva
//! organ (a house organ of every profile) writes CLAUDE.md, the handoff and card-shape docs
//! and ops/just/jiva.just; `.jiva/` is ignored; a repeat `lilith add jiva` changes nothing.
mod common;
use common::{lilith, new_json, snapshot};
use std::fs;
use std::path::Path;
use std::process::Command;

const FILES: &[&str] = &[
    "CLAUDE.md",
    "docs/CARDS.md",
    "docs/HANDOFF.md",
    "docs/plans/README.md",
    "ops/just/jiva.just",
];

fn read(n: &Path, rel: &str) -> String {
    fs::read_to_string(n.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[test]
fn every_profile_renders_the_hive_files() {
    let t = tempfile::tempdir().expect("tempdir");
    for p in ["cli", "daemon", "server", "site", "desktop", "full"] {
        let n = t.path().join(p);
        let (code, v) = new_json(&n, &["--profile", p]);
        assert_eq!(code, 0, "{p}: {v}");
        for f in FILES {
            let s = read(&n, f);
            for var in ["{{title}}", "{{name}}", "{{domain}}"] {
                assert!(!s.contains(var), "{p} {f}: unfilled {var}\n{s}");
            }
        }
        let claude = read(&n, "CLAUDE.md");
        assert!(claude.lines().count() <= 14, "{p}: CLAUDE.md is short");
        assert!(claude.lines().any(|l| l.trim() == "@AGENTS.md"), "{claude}");
        assert!(
            n.join("AGENTS.md").is_file(),
            "{p}: the @AGENTS.md pointer resolves"
        );
        for want in ["one shared branch", "just pickup"] {
            assert!(claude.to_lowercase().contains(want), "{p}: {want}");
        }
        let ignore = read(&n, ".gitignore");
        assert!(ignore.lines().any(|l| l.trim() == "/.jiva/"), "{ignore}");
        let jf = read(&n, "justfile");
        assert!(jf.contains("import? 'ops/just/jiva.just'"), "{jf}");
        let agents = read(&n, "AGENTS.md");
        for want in ["Paths:", "<=40 lines", "pathspec", "claim", "DNS"] {
            assert!(agents.contains(want), "{p}: AGENTS.md lacks {want}");
        }
        let plans = read(&n, "docs/plans/README.md");
        for want in ["Files:", "Steps:", "Proof:", "Done-when:"] {
            assert!(plans.contains(want), "{p}: card shape lacks {want}");
        }
    }
}

#[test]
fn hive_recipe_never_downloads_and_recipes_list() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = t.path().join("n");
    assert_eq!(new_json(&n, &["--profile", "cli"]).0, 0);
    let just = read(&n, "ops/just/jiva.just");
    for bad in ["curl", "wget", "git clone", "cargo install", "npm i"] {
        assert!(!just.contains(bad), "hive must not fetch ({bad})");
    }
    assert!(just.contains("command -v jiva"), "hive checks PATH first");
    if let Ok(o) = Command::new("just").arg("--list").current_dir(&n).output() {
        let list = String::from_utf8_lossy(&o.stdout);
        for r in ["pickup", "cards", "st", "q", "hive"] {
            assert!(
                list.lines().any(|l| l.trim_start().starts_with(r)),
                "{r} missing:\n{list}{}",
                String::from_utf8_lossy(&o.stderr)
            );
        }
    }
}

#[test]
fn check_script_carries_the_line_and_note_caps() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = t.path().join("n");
    assert_eq!(new_json(&n, &["--profile", "cli"]).0, 0);
    let run = || {
        Command::new("bash")
            .arg("scripts/check.sh")
            .current_dir(&n)
            .output()
    };
    assert!(run().expect("check").status.success());
    fs::write(n.join("notes/long.md"), "x\n".repeat(31)).expect("plant note");
    let o = run().expect("check");
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        !o.status.success() && out.contains("notes/long.md"),
        "{out}"
    );
}

#[test]
fn add_jiva_again_is_a_no_op() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = t.path().join("n");
    assert_eq!(new_json(&n, &[]).0, 0);
    let before = snapshot(&n);
    std::thread::sleep(std::time::Duration::from_millis(20));
    let d = n.to_str().expect("utf8");
    let out = lilith(&["add", "jiva", "--dir", d, "--json"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(snapshot(&n), before, "repeat add jiva changed the tree");
}
