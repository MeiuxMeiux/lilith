//! B10-02: `lilith add` / `lilith remove` on a temp "Nocturne" product. remove disables
//! only: plugin dirs, migrations and data stay byte-identical; unknown plugin = 2,
//! malformed or dirty lilith.toml = 5 with every file untouched; repeats are no-ops.
mod common;
use common::{lilith, new_json, snapshot};
use serde_json::Value;
use std::fs;
use std::path::Path;

fn run(verb: &str, id: &str, dir: &Path) -> (i32, Value) {
    let d = dir.to_str().expect("utf8 temp path");
    let out = lilith(&[verb, id, "--dir", d, "--json"]);
    let v: Value = serde_json::from_slice(&out.stdout).expect("json envelope");
    (out.status.code().unwrap_or(-1), v)
}

fn product(t: &Path) -> std::path::PathBuf {
    let n = t.join("n");
    let (code, _) = new_json(&n, &["--plugins", "mail"]);
    assert_eq!(code, 0);
    n
}

fn read(n: &Path, rel: &str) -> String {
    fs::read_to_string(n.join(rel)).expect("read")
}

#[test]
fn add_then_remove_edits_manifest_and_features_only() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = product(t.path());
    let (code, v) = run("add", "content", &n);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["schema"], "lilith.cli/add@1");
    assert!(read(&n, "lilith.toml").contains("plugins = [\"mail\", \"content\"]"));
    assert!(read(&n, "lilith.toml").starts_with("# Nocturne: the single source"));
    let cargo = read(&n, "apps/server/Cargo.toml");
    assert!(
        cargo.contains("default = [\"mail\", \"content\"]")
            && cargo.contains("content = [\"lilithd/content\"]")
    );
    assert!(cargo.contains("# One feature per plugin"), "comments kept");
    assert!(read(&n, "apps/server/src/main.rs").contains("cfg!(feature = \"content\")"));
    assert!(n.join("lilith.toml.bak").is_file() && n.join("apps/server/Cargo.toml.bak").is_file());

    fs::create_dir_all(n.join("plugins/mail/migrations")).expect("mkdir");
    fs::write(n.join("plugins/mail/migrations/0001_init.sql"), "-- mail\n").expect("sql");
    fs::create_dir_all(n.join("data")).expect("mkdir");
    fs::write(n.join("data/nocturne.store"), b"rows").expect("data");
    let keep = snapshot(&n.join("plugins"));
    let keep_data = snapshot(&n.join("data"));
    let (code, v) = run("remove", "mail", &n);
    assert_eq!(code, 0, "{v}");
    let cargo = read(&n, "apps/server/Cargo.toml");
    assert!(!cargo.contains("mail"), "{cargo}");
    assert!(read(&n, "lilith.toml").contains("plugins = [\"content\"]"));
    assert!(!read(&n, "apps/server/src/main.rs").contains("\"mail\""));
    assert_eq!(snapshot(&n.join("plugins")), keep, "plugin dir untouched");
    assert_eq!(snapshot(&n.join("data")), keep_data, "data untouched");
    let stays: Vec<&str> = v["data"]["stays"]
        .as_array()
        .expect("stays")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(stays, ["plugins/mail", "plugins/mail/migrations", "data"]);
    assert!(
        n.join("lilith.toml.bak.1").is_file(),
        "second backup never replaces the first"
    );
}

#[test]
fn repeats_are_idempotent_noops() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = product(t.path());
    let before = snapshot(&n);
    let (code, v) = run("add", "mail", &n);
    assert_eq!(code, 0);
    assert_eq!(v["data"]["changed"], serde_json::json!([]));
    assert!(v["data"]["notes"][0]
        .as_str()
        .is_some_and(|s| s.contains("already enabled")));
    let (code, v) = run("remove", "content", &n);
    assert_eq!(code, 0);
    assert!(v["data"]["notes"][0]
        .as_str()
        .is_some_and(|s| s.contains("already absent")));
    assert_eq!(snapshot(&n), before, "no file written, no .bak");
}

#[test]
fn unknown_plugin_is_usage_and_untouched() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = product(t.path());
    let before = snapshot(&n);
    for verb in ["add", "remove"] {
        let (code, v) = run(verb, "nocturne-games", &n);
        assert_eq!(code, 2, "{v}");
        assert_eq!(v["error"]["code"], "usage");
    }
    assert_eq!(lilith(&["add", "--json"]).status.code(), Some(2));
    assert_eq!(snapshot(&n), before);
}
