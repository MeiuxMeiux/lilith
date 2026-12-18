//! REL-14 part 2: `lilith relink` switches a product between path and git mode, and
//! `lilith doctor` names the mode. No network: git mode is read as text and by
//! `cargo metadata --no-deps --offline`.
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

fn sdk_source(dir: &Path) -> Option<String> {
    let meta = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .current_dir(dir)
        .output()
        .expect("cargo metadata");
    assert!(
        meta.status.success(),
        "{}",
        String::from_utf8_lossy(&meta.stderr)
    );
    let v: Value = serde_json::from_slice(&meta.stdout).expect("json");
    let deps = v["packages"][0]["dependencies"].as_array().cloned()?;
    let d = deps.into_iter().find(|d| d["name"] == "lilith-sdk")?;
    d["source"].as_str().map(String::from)
}

#[test]
fn relink_round_trips_and_doctor_names_the_mode() {
    let t = tempfile::tempdir().expect("tempdir");
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let checkout = checkout.canonicalize().expect("checkout");
    let n = t.path().join("n");
    assert_eq!(new_json(&n, &["--profile", "daemon"]).0, 0);
    let before = manifests(&n);
    let row = link_row(&n);
    assert_eq!(row["status"], "pass", "{row}");
    assert!(
        row["detail"]
            .as_str()
            .is_some_and(|d| d.starts_with("path mode: ")),
        "{row}"
    );

    let (code, v) = run_in(
        &n,
        &["relink", "--lilith-git", URL, "--lilith-tag", TAG, "--json"],
    );
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["data"]["mode"], "git", "{v}");
    assert!(v["data"]["deps"].as_u64().is_some_and(|d| d >= 2), "{v}");
    for (f, text) in manifests(&n) {
        assert!(
            !text.contains(&*checkout.to_string_lossy()),
            "{f}: names the checkout"
        );
        assert!(
            !text.contains("path = \"../"),
            "{f}: a relative lilith path left"
        );
    }
    assert_eq!(
        sdk_source(&n.join("apps/daemon")),
        Some(format!("git+{URL}?tag={TAG}"))
    );
    let row = link_row(&n);
    assert_eq!(row["status"], "pass", "{row}");
    assert_eq!(
        row["detail"].as_str(),
        Some(&*format!("git mode: {URL} @ {TAG} (2 deps)"))
    );

    let p = checkout.to_str().expect("utf8");
    let (code, v) = run_in(&n, &["relink", "--lilith-path", p, "--json"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(
        manifests(&n),
        before,
        "path -> git -> path is the generated text"
    );
    let (code, v) = run_in(&n, &["relink", "--lilith-path", p, "--json"]);
    assert_eq!(
        (code, v["data"]["changed"].as_array().map(Vec::len)),
        (0, Some(0)),
        "{v}"
    );
}
