//! DS-02: every shipped plugin is known to `lilith new` / `lilith add`; requirements come
//! along (intake brings pricing); unknown ids are refused with the full list; and the
//! product's plugin list decides what lilithd compiles in (`cargo tree`, offline, no
//! build): listed = `lilithd/<id>` on, removed = off. The pre-commit hook renders runnable.
mod common;
use common::{lilith, new_json};
use std::path::Path;
use std::process::Command;

const SHIPPED: &[&str] = &[
    "intake", "pricing", "tickets", "media", "credits", "commerce", "desk", "sms", "releases",
];

fn read(n: &Path, rel: &str) -> String {
    std::fs::read_to_string(n.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// lilithd's activated features in the product's server, from `cargo tree --offline`.
fn lilithd_features(dir: &Path) -> Vec<String> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    std::fs::copy(repo, dir.join("Cargo.lock")).expect("lock");
    let out = Command::new(env!("CARGO"))
        .args([
            "tree",
            "--offline",
            "-q",
            "-e",
            "normal",
            "--prefix",
            "none",
        ])
        .args(["-f", "{p}|{f}", "-p", "nocturne-server"])
        .current_dir(dir)
        .output()
        .expect("cargo tree");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let line = text
        .lines()
        .find(|l| l.starts_with("lilithd "))
        .expect("lilithd in tree");
    let f = line.trim_end_matches(" (*)").split_once('|').expect("|").1;
    f.split(',')
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

fn addrm(verb: &str, id: &str, dir: &Path) -> (i32, String) {
    let out = lilith(&[verb, id, "--dir", dir.to_str().expect("utf8"), "--json"]);
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into(),
    )
}

#[test]
fn new_accepts_every_shipped_plugin_and_refuses_unknown_with_the_list() {
    let t = tempfile::tempdir().expect("tempdir");
    for id in SHIPPED {
        let (code, v) = new_json(&t.path().join(id), &["--plugins", id]);
        assert_eq!(code, 0, "{id}: {v}");
    }
    let n = t.path().join("intake");
    assert!(read(&n, "lilith.toml").contains("plugins = [\"pricing\", \"intake\"]"));
    let cargo = read(&n, "apps/server/Cargo.toml");
    assert!(
        cargo.contains("intake = [\"pricing\", \"lilithd/intake\"]"),
        "{cargo}"
    );
    let host = cargo
        .lines()
        .find(|l| l.starts_with("lilithd = "))
        .expect("lilithd dep");
    assert!(
        host.ends_with("default-features = false }"),
        "passkeys only: {host}"
    );
    let out = lilith(&[
        "new",
        "x",
        "--dir",
        t.path().join("x").to_str().expect("utf8"),
        "--plugins",
        "nope",
    ]);
    let err =
        String::from_utf8_lossy(&out.stderr).to_string() + &String::from_utf8_lossy(&out.stdout);
    assert_ne!(out.status.code(), Some(0));
    for id in SHIPPED.iter().chain(&["content", "mail", "changelog"]) {
        assert!(err.contains(id), "known list lacks {id}: {err}");
    }
}

#[test]
fn product_list_enables_and_disables_lilithd_plugins() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = t.path().join("n");
    let (code, v) = new_json(&n, &["--plugins", "content"]);
    assert_eq!(code, 0, "{v}");
    let f = lilithd_features(&n);
    assert!(
        f.contains(&"content".into()) && !f.contains(&"passphrase".into()),
        "{f:?}"
    );
    for off in ["mail", "intake", "pricing", "commerce", "backups"] {
        assert!(
            !f.contains(&off.into()),
            "{off} compiled in although not listed: {f:?}"
        );
    }
    let (code, out) = addrm("add", "intake", &n);
    assert_eq!(code, 0, "{out}");
    assert!(read(&n, "lilith.toml").contains("plugins = [\"content\", \"pricing\", \"intake\"]"));
    let f = lilithd_features(&n);
    assert!(
        f.contains(&"intake".into()) && f.contains(&"pricing".into()),
        "{f:?}"
    );
    let (code, out) = addrm("remove", "pricing", &n);
    assert_eq!(code, 2, "pricing is required by intake: {out}");
    let (code, out) = addrm("remove", "intake", &n);
    assert_eq!(code, 0, "{out}");
    let f = lilithd_features(&n);
    assert!(!f.contains(&"intake".into()), "removed yet compiled: {f:?}");
}

#[test]
fn pre_commit_hook_never_runs_bare_oss_guard() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = t.path().join("n");
    let (code, v) = new_json(&n, &["--profile", "full"]);
    assert_eq!(code, 0, "{v}");
    let hook = read(&n, ".githooks/pre-commit");
    assert!(hook.contains("oss-guard scan --staged"), "{hook}");
    let bare = hook
        .lines()
        .any(|l| l.trim_end().ends_with("exec oss-guard"));
    assert!(!bare, "bare oss-guard prints usage and exits 1: {hook}");
    let st = Command::new("bash")
        .args(["-n", ".githooks/pre-commit"])
        .current_dir(&n)
        .status();
    assert!(st.expect("bash").success(), "hook does not parse");
}
