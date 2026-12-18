//! W1-40/W3-01: every profile links lilith live; cli/daemon/desktop build with no web, Tauri
//! or async crate (sizes: `cargo test -p lilith-cli --test new_profiles -- --nocapture`),
//! server/full are `cargo tree` only. `lilith add <organ>` never overwrites.
mod common;
use common::*;
use std::path::Path;
use std::process::Command;

const WEB: &[&str] = &[
    "tauri", "wry", "webkit", "webview", "axum", "hyper", "tokio",
];

fn cargo(dir: &Path, target: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO"))
        .args(args)
        .args(["--offline", "-q"])
        .env("CARGO_TARGET_DIR", target)
        .current_dir(dir)
        .output()
        .expect("cargo");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "cargo {args:?} in {}: {err}",
        dir.display()
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn toml(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).expect(rel)
}

fn add(dir: &Path, what: &str) -> (i32, serde_json::Value) {
    let d = dir.to_str().expect("utf8");
    let out = lilith(&["add", what, "--dir", d, "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    (out.status.code().unwrap_or(-1), v)
}

#[test]
fn every_profile_builds_lean_and_reports_size() {
    let t = tempfile::tempdir().expect("tempdir");
    let target = t.path().join("target");
    // (profile, release bins built; empty = web host, tree only)
    for (profile, bins) in [
        ("cli", &["nocturne"][..]),
        ("daemon", &["nocturne-daemon"]),
        ("server", &[]),
        ("desktop", &["nocturne"]),
        ("full", &[]),
    ] {
        let dir = t.path().join(profile);
        let (code, v) = new_json(&dir, &["--profile", profile]);
        assert_eq!(code, 0, "{v}");
        let check = Command::new("bash")
            .arg("scripts/check.sh")
            .current_dir(&dir)
            .output();
        let out = check.expect("check.sh");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
        let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
        std::fs::copy(lock, dir.join("Cargo.lock")).expect("lock: offline, same versions");
        let tree = cargo(&dir, &target, &["tree", "-e", "normal", "--prefix", "none"]);
        let crates: Vec<&str> = tree.lines().filter(|l| !l.trim().is_empty()).collect();
        assert!(
            tree.contains("lilith-sdk v"),
            "{profile}: lilith not linked"
        );
        if bins.is_empty() {
            assert!(tree.contains("axum v"), "{profile}: no web host");
            eprintln!("profile {profile:8} crates {:3} (tree only)", crates.len());
            continue;
        }
        for w in WEB {
            assert!(!tree.contains(w), "{profile}: {w} in tree:\n{tree}");
        }
        cargo(&dir, &target, &["build", "--release", "--workspace"]);
        for b in bins {
            let size = std::fs::metadata(target.join("release").join(b))
                .expect(b)
                .len();
            eprintln!(
                "profile {profile:8} crates {:3} bin {b:16} {size:>9} bytes",
                crates.len()
            );
        }
    }
    // desktop: Tauri lives only in apps/desktop/src-tauri, its own workspace
    let d = t.path().join("desktop");
    assert!(toml(&d, "apps/desktop/src-tauri/Cargo.toml").contains("[workspace]"));
    assert!(!toml(&d, "Cargo.toml").contains("desktop"));
}

#[test]
fn cli_grows_by_organ_and_never_overwrites() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("n");
    assert_eq!(new_json(&dir, &["--profile", "cli"]).0, 0);
    assert!(!dir.join("apps/server").exists() && !dir.join("site").exists());
    assert!(toml(&dir, "lilith.toml")
        .contains("organs = [\"cli\", \"tiamat\", \"leviathan\", \"jiva\"]"));
    // a plugin needs the server organ first
    assert_eq!(add(&dir, "content").0, 5);
    let (code, v) = add(&dir, "server");
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["data"]["added"], serde_json::json!(["server", "ops"]));
    assert!(toml(&dir, "Cargo.toml").contains("members = [\"apps/cli\", \"apps/server\"]"));
    assert!(toml(&dir, "lilith.toml").contains("\"server\", \"ops\"]"));
    assert_eq!(add(&dir, "content").0, 0, "plugin after server");
    // repeat = nothing new; a site pulls brand; a changed organ file is a conflict
    let (code, v) = add(&dir, "server");
    assert_eq!(
        (code, v["data"]["added"].clone()),
        (0, serde_json::json!([]))
    );
    std::fs::create_dir_all(dir.join("brand")).expect("mkdir");
    std::fs::write(dir.join("brand/brand.toml"), "# mine\n").expect("plant");
    let (code, v) = add(&dir, "site");
    assert_eq!(code, 6, "{v}");
    assert_eq!(toml(&dir, "brand/brand.toml"), "# mine\n");
    let organs = toml(&dir, "lilith.toml");
    let organs = organs
        .lines()
        .find(|l| l.starts_with("organs = "))
        .expect("organs");
    assert!(
        !organs.contains("\"site\""),
        "no manifest change on conflict: {organs}"
    );
    assert_eq!(
        lilith(&["remove", "server", "--dir", dir.to_str().expect("utf8")])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        new_json(
            &t.path().join("x"),
            &["--profile", "cli", "--plugins", "mail"]
        )
        .0,
        2
    );
    assert_eq!(new_json(&t.path().join("y"), &["--profile", "nope"]).0, 2);
}
