//! BETA-NEW-02: `lilith new --profile desktop` renders a locked-down Tauri 2 app. Every window
//! has exactly one capability with a minimal scope, CSP on, no shell, updater off and no
//! signing key referenced; renderer: new_desktop_renderer; compile: new_desktop_build.
mod common;
use common::*;
use serde_json::Value;
use std::path::Path;

/// The only permissions a generated window may start with.
const ALLOWED: [&str; 1] = ["core:default"];

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn json(p: &Path) -> Value {
    serde_json::from_str(&read(p)).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn render() -> (tempfile::TempDir, std::path::PathBuf) {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("n");
    let (code, v) = new_json(&dir, &["--profile", "desktop"]);
    assert_eq!(code, 0, "{v}");
    (t, dir)
}

#[test]
fn every_window_has_one_minimal_capability() {
    let (_t, dir) = render();
    let tauri = dir.join("apps/desktop/src-tauri");
    let conf = json(&tauri.join("tauri.conf.json"));
    let wins: Vec<&str> = conf["app"]["windows"]
        .as_array()
        .expect("windows")
        .iter()
        .map(|w| w["label"].as_str().expect("label"))
        .collect();
    assert!(!wins.is_empty());
    let mut seen = vec![];
    for f in files(&tauri.join("capabilities")) {
        let cap = json(&f);
        for p in cap["permissions"].as_array().expect("permissions") {
            let p = p
                .as_str()
                .unwrap_or_else(|| panic!("scoped permission object in {f:?}"));
            assert!(
                ALLOWED.contains(&p),
                "{}: {p} beyond {ALLOWED:?}",
                f.display()
            );
        }
        assert!(
            cap.get("remote").is_none(),
            "remote urls get IPC: {}",
            f.display()
        );
        for w in cap["windows"].as_array().expect("windows") {
            let w = w.as_str().expect("window label");
            assert!(w != "*" && wins.contains(&w), "{}: window {w}", f.display());
            seen.push(w.to_string());
        }
    }
    seen.sort();
    let mut want: Vec<String> = wins.iter().map(|s| s.to_string()).collect();
    want.sort();
    assert_eq!(seen, want, "one capability per window");
}

#[test]
fn csp_on_no_shell_updater_off_no_signing_key() {
    let (_t, dir) = render();
    let app = dir.join("apps/desktop");
    let conf = json(&app.join("src-tauri/tauri.conf.json"));
    let sec = &conf["app"]["security"];
    let csp = sec["csp"].as_str().expect("csp on");
    for d in [
        "default-src 'self'",
        "script-src 'self'",
        "object-src 'none'",
    ] {
        assert!(csp.contains(d), "{d} missing: {csp}");
    }
    assert!(!csp.contains("unsafe-") && !csp.contains('*'), "{csp}");
    assert!(sec.get("dangerousDisableAssetCspModification").is_none());
    assert_eq!(conf["app"]["withGlobalTauri"], false);
    assert_eq!(conf["plugins"]["updater"]["active"], false);
    assert_eq!(conf["bundle"]["createUpdaterArtifacts"], false);
    assert!(conf["plugins"].get("shell").is_none());
    let toml = read(&app.join("src-tauri/Cargo.toml"));
    for bad in [
        "tauri-plugin-shell",
        "tauri-plugin-updater",
        "tauri-plugin-fs",
    ] {
        assert!(!toml.contains(bad), "{bad} linked");
    }
    for f in files(&app) {
        let t = read(&f).to_lowercase();
        for bad in [
            "private_key",
            "private key-----",
            "signing_private",
            "certificatethumbprint",
            "signingidentity\": \"",
        ] {
            assert!(!t.contains(bad), "{}: {bad}", f.display());
        }
    }
}
