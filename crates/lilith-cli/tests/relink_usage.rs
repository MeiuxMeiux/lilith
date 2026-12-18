//! REL-14 part 2: doctor warns on mixed lilith links; bad `lilith relink` flags are
//! usage errors that write nothing.
mod common;
use common::*;
use serde_json::Value;
use std::path::Path;
use std::process::Command;

const URL: &str = "https://example.invalid/nocturne/lilith.git";
const TAG: &str = "v0.1.0-beta";

fn run_in(dir: &Path, args: &[&str]) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run lilith");
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    (out.status.code().unwrap_or(-1), v)
}

fn manifests(root: &Path) -> Vec<(String, String)> {
    let f = files(root)
        .into_iter()
        .filter(|p| p.ends_with("Cargo.toml"));
    f.map(|p| {
        (
            p.display().to_string(),
            std::fs::read_to_string(&p).expect("read"),
        )
    })
    .collect()
}

/// The doctor `lilith_link` row (doctor may exit 5 on host checks; the row is there anyway).
fn link_row(dir: &Path) -> Value {
    let (_, v) = run_in(dir, &["doctor", "--json"]);
    let rows = v["data"]["checks"].as_array().cloned().unwrap_or_default();
    let row = rows.into_iter().find(|c| c["id"] == "lilith_link");
    row.unwrap_or_else(|| panic!("no lilith_link row: {v}"))
}
#[test]
fn doctor_warns_on_mixed_links() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = t.path().join("n");
    assert_eq!(new_json(&n, &["--profile", "cli"]).0, 0);
    let m = n.join("apps/cli/Cargo.toml");
    let text = std::fs::read_to_string(&m).expect("read");
    let (head, tail) = text.split_once("lilith-sdk = {").expect("sdk line");
    let tail = tail.split_once('\n').expect("eol").1;
    let mixed = format!("{head}lilith-sdk = {{ git = \"{URL}\", tag = \"{TAG}\" }}\n{tail}");
    std::fs::write(&m, mixed).expect("write");
    let row = link_row(&n);
    assert_eq!(row["status"], "warn", "{row}");
    assert!(
        row["detail"]
            .as_str()
            .is_some_and(|d| d.starts_with("mixed: ")),
        "{row}"
    );
    assert!(
        row["fix"]
            .as_str()
            .is_some_and(|f| f.contains("lilith relink")),
        "{row}"
    );
}

#[test]
fn relink_usage_errors_write_nothing() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = t.path().join("n");
    assert_eq!(new_json(&n, &["--profile", "cli"]).0, 0);
    let before = manifests(&n);
    for args in [
        vec!["relink", "--json"],
        vec!["relink", "--lilith-git", URL, "--json"],
        vec![
            "relink",
            "--lilith-git",
            "http://plain.invalid/x",
            "--lilith-tag",
            TAG,
            "--json",
        ],
        vec![
            "relink",
            "--lilith-tag",
            TAG,
            "--lilith-path",
            ".",
            "--json",
        ],
        vec!["relink", "--bogus", "x", "--json"],
    ] {
        let (code, v) = run_in(&n, &args);
        assert_eq!(code, 2, "{args:?}: {v}");
    }
    assert_eq!(manifests(&n), before);
    let empty = t.path().join("empty");
    std::fs::create_dir(&empty).expect("mkdir");
    let (code, v) = run_in(
        &empty,
        &["relink", "--lilith-git", URL, "--lilith-tag", TAG, "--json"],
    );
    assert_eq!(code, 2, "{v}");
    assert!(files(&empty).is_empty(), "wrote into a dir with no product");
}
