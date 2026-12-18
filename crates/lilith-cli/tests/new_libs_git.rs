//! REL-14: `--lilith-git <url> --lilith-tag <tag>` links every lilith dependency by git +
//! tag, so a generated product holds no local path to a lilith checkout in any manifest.
//! No network: the manifests are read as text and by `cargo metadata --no-deps --offline`.
mod common;
use common::*;
use std::path::Path;
use std::process::Command;

const URL: &str = "https://example.invalid/nocturne/lilith.git";
const TAG: &str = "v0.1.0-beta";

fn manifests(root: &Path) -> Vec<(String, String)> {
    files(root)
        .into_iter()
        .filter(|p| p.ends_with("Cargo.toml"))
        .map(|p| {
            let text = std::fs::read_to_string(root.join(&p)).expect("read");
            (p.display().to_string(), text)
        })
        .collect()
}

#[test]
fn git_mode_writes_git_tag_deps_and_no_local_path() {
    let t = tempfile::tempdir().expect("tempdir");
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let checkout = checkout.canonicalize().expect("checkout");
    for p in ["cli", "daemon", "site"] {
        let n = t.path().join(p);
        let args = ["--profile", p, "--lilith-git", URL, "--lilith-tag", TAG];
        let (code, v) = new_json(&n, &args);
        assert_eq!(code, 0, "{p}: {v}");
        assert!(
            !n.join("Cargo.lock").exists(),
            "{p}: no path-mode lock copied"
        );
        let mut lilith_deps = 0;
        for (f, text) in manifests(&n) {
            assert!(
                !text.contains(&*checkout.to_string_lossy()),
                "{p} {f}: names the checkout"
            );
            let v: toml::Table = text.parse().unwrap_or_else(|e| panic!("{f}: {e}"));
            let deps = v.get("dependencies").and_then(|d| d.as_table());
            for (k, d) in deps.into_iter().flatten() {
                if k.starts_with("lilith") {
                    lilith_deps += 1;
                    assert_eq!(d.get("git").and_then(|x| x.as_str()), Some(URL), "{f} {k}");
                    assert_eq!(d.get("tag").and_then(|x| x.as_str()), Some(TAG), "{f} {k}");
                    assert!(d.get("path").is_none(), "{f} {k}: path in git mode");
                }
            }
        }
        assert!(lilith_deps >= 2, "{p}: {lilith_deps} lilith deps");
        let meta = Command::new(env!("CARGO"))
            .args([
                "metadata",
                "--format-version",
                "1",
                "--no-deps",
                "--offline",
            ])
            .current_dir(&n)
            .output()
            .expect("cargo metadata");
        let err = String::from_utf8_lossy(&meta.stderr);
        assert!(meta.status.success(), "{p}: {err}");
        let v: serde_json::Value = serde_json::from_slice(&meta.stdout).expect("json");
        let src = v["packages"][0]["dependencies"]
            .as_array()
            .expect("deps")
            .iter()
            .find(|d| d["name"] == "lilith-sdk")
            .and_then(|d| d["source"].as_str())
            .map(String::from);
        assert_eq!(src, Some(format!("git+{URL}?tag={TAG}")), "{p}");
    }
}

#[test]
fn path_mode_stays_the_default() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = t.path().join("n");
    assert_eq!(new_json(&n, &["--profile", "cli"]).0, 0);
    let cargo = std::fs::read_to_string(n.join("apps/cli/Cargo.toml")).expect("read");
    assert!(cargo.contains("lilith-sdk = { path = ") && !cargo.contains("git ="));
}

#[test]
fn bad_link_flags_are_usage_errors() {
    let t = tempfile::tempdir().expect("tempdir");
    for (i, extra) in [
        vec!["--lilith-git", URL],
        vec!["--lilith-tag", TAG],
        vec![
            "--lilith-git",
            URL,
            "--lilith-tag",
            TAG,
            "--lilith-path",
            ".",
        ],
        vec![
            "--lilith-git",
            "http://plain.invalid/x",
            "--lilith-tag",
            TAG,
        ],
        vec![
            "--lilith-git",
            "https://x.invalid/a\"b",
            "--lilith-tag",
            TAG,
        ],
        vec!["--lilith-git", URL, "--lilith-tag", "-v1"],
        vec!["--lilith-git", URL, "--lilith-tag", "v1;rm"],
        vec![
            "--lilith-git",
            URL,
            "--lilith-git",
            URL,
            "--lilith-tag",
            TAG,
        ],
    ]
    .iter()
    .enumerate()
    {
        let n = t.path().join(format!("n{i}"));
        let (code, v) = new_json(&n, extra);
        assert_eq!(code, 2, "{extra:?}: {v}");
        assert!(!n.join("lilith.toml").exists(), "{extra:?}: wrote files");
    }
}
