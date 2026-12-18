//! X12-02: `lilith help --contract` matches the golden lines, and scripts/clicontract.sh
//! fails when a fixture tree drops or retypes a flag but passes when one is added.
//! X12-02b: the bump path (scope version up) lets that scope, and only it, lose lines.
#[path = "common/golden.rs"]
mod golden;
use golden::*;
use std::path::Path;
use std::process::Command;

fn detector(root: &Path, current: &Path) -> (bool, String) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/clicontract.sh");
    let out = Command::new("bash")
        .arg(script)
        .arg(root)
        .arg(current)
        .output()
        .expect("run clicontract.sh");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

/// Temp tree holding `golden` as the committed lines, plus a `current` file.
fn tree(golden: &str, current: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let t = tempfile::tempdir().expect("tempdir");
    let g = t.path().join("crates/lilith-cli/tests/golden");
    std::fs::create_dir_all(&g).expect("mkdir");
    std::fs::write(g.join("help.lines"), golden).expect("write");
    let cur = t.path().join("current.lines");
    std::fs::write(&cur, current).expect("write");
    (t, cur)
}

fn contract() -> String {
    let out = lilith(&["help".into(), "--contract".into()]);
    assert!(out.status.success());
    String::from_utf8(out.stdout).expect("utf8")
}

#[test]
fn contract_lines_match_golden_and_detector_passes() {
    let text = contract();
    check("help.lines", &text);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (t, cur) = tree("", &text);
    let (ok, out) = detector(&root, &cur);
    assert!(ok, "{out}");
    drop(t);
}

#[test]
fn removing_or_retyping_breaks_adding_passes() {
    let text = contract();
    let flag = "cmd new flag --yes bool";
    assert!(text.lines().any(|l| l == flag), "fixture flag missing");
    let removed: String = text
        .lines()
        .filter(|l| *l != flag)
        .map(|l| format!("{l}\n"))
        .collect();
    let (_t, cur) = tree(&text, &removed);
    let (ok, out) = detector(cur.parent().expect("root"), &cur);
    assert!(
        !ok && out.contains("BREAKING") && out.contains(flag),
        "{out}"
    );

    let retyped = text.replace(flag, "cmd new flag --yes string");
    let (_t, cur) = tree(&text, &retyped);
    assert!(
        !detector(cur.parent().expect("root"), &cur).0,
        "retype passed"
    );

    let exit = text.replace("exit 6 conflict\n", "");
    let (_t, cur) = tree(&text, &exit);
    assert!(
        !detector(cur.parent().expect("root"), &cur).0,
        "exit code removal passed"
    );

    let added = format!("{text}cmd new flag --dry-run bool\n");
    let (_t, cur) = tree(&text, &added);
    let (ok, out) = detector(cur.parent().expect("root"), &cur);
    assert!(
        ok && out.contains("added: cmd new flag --dry-run bool"),
        "{out}"
    );
}

fn judge(golden: &str, current: &str) -> (bool, String) {
    let (_t, cur) = tree(golden, current);
    detector(cur.parent().expect("root"), &cur)
}

#[test]
fn bump_path_accepts_the_v1_to_v2_renumbering() {
    let text = contract();
    let v1 = std::fs::read_to_string(golden_dir().join("help.v1.lines")).expect("v1");
    let (ok, out) = judge(&v1, &text);
    assert!(ok, "{out}");
    assert!(
        out.contains("bumped contract 1->2, allowed: exit 3 refused"),
        "{out}"
    );
    assert!(out.contains("bumped cmd new 1->2"), "{out}");
    // the same renumbering without the version bump is breaking
    let unbumped: String = text
        .lines()
        .filter(|l| !l.contains(" version "))
        .map(|l| format!("{l}\n"))
        .collect();
    let (ok, out) = judge(&v1, &unbumped);
    assert!(
        !ok && out.contains("BREAKING, removed or retyped: exit 3 refused"),
        "{out}"
    );
}

#[test]
fn a_bump_only_covers_its_own_scope() {
    let text = contract();
    let bumped = text.replace("cmd new version 2", "cmd new version 3");
    let gone = bumped.replace("cmd new flag --yes bool\n", "");
    assert!(judge(&text, &gone).0, "bumped scope removal refused");
    let other = gone.replace("cmd doctor flag --json bool\n", "");
    let (ok, out) = judge(&text, &other);
    assert!(
        !ok && out.contains("removed or retyped: cmd doctor flag --json"),
        "{out}"
    );
    let down = text.replace("cmd new version 2", "cmd new version 1");
    assert!(!judge(&text, &down).0, "version decrease passed");
    let dropped: String = text
        .lines()
        .filter(|l| !l.starts_with("cmd version "))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(!judge(&text, &dropped).0, "command removal passed");
}
