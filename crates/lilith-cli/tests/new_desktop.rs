//! W1-19: `lilith new --targets web,desktop` writes the Tauri 2 template as text.
//! The rendered config and capability are parsed and held to the security rules.
mod common;
use common::*;
use serde_json::Value;
use std::path::Path;

const PLACEHOLDER: &str = "PLACEHOLDER-OWNER-SETS-UPDATER-PUBLIC-KEY";

fn json(p: &Path) -> Value {
    let t = std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    assert!(!t.contains("{{"), "unfilled key in {}", p.display());
    serde_json::from_str(&t).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| strings(x, out)),
        Value::Object(o) => o.values().for_each(|x| strings(x, out)),
        _ => {}
    }
}

#[test]
fn desktop_config_and_capability_are_locked_down() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("n");
    let (code, v) = new_json(&dir, &["--targets", "web,desktop"]);
    assert_eq!(code, 0, "{v}");
    let tauri = dir.join("apps/desktop/src-tauri");
    let conf = json(&tauri.join("tauri.conf.json"));
    assert_eq!(conf["productName"], "Nocturne");
    assert_eq!(conf["app"]["withGlobalTauri"], false);
    let csp = conf["app"]["security"]["csp"].as_str().expect("csp string");
    assert!(
        csp.contains("default-src 'self'") && !csp.contains("unsafe-"),
        "{csp}"
    );
    let up = &conf["plugins"]["updater"];
    assert_eq!(up["active"], false);
    assert_eq!(up["pubkey"], PLACEHOLDER);
    assert_eq!(conf["bundle"]["createUpdaterArtifacts"], false);
    assert_eq!(conf["build"]["frontendDist"], "../web");
    let html = std::fs::read_to_string(dir.join("apps/desktop/web/index.html")).expect("html");
    assert!(html.contains("src=\"kit/li-kit.js\"") && !html.contains("style="));

    let cap = json(&tauri.join("capabilities/main.json"));
    assert_eq!(cap["windows"], serde_json::json!(["main"]));
    let mut all = vec![];
    strings(&cap, &mut all);
    for s in &all {
        assert!(!s.starts_with("shell:"), "shell permission: {s}");
        if s.starts_with("fs:") || s.starts_with('$') || s.contains('/') {
            let ok = s.starts_with("$APPDATA") || s.starts_with("../gen/schemas");
            assert!(ok, "fs scope outside $APPDATA: {s}");
        }
    }
    let main = std::fs::read_to_string(tauri.join("src/main.rs")).expect("main.rs");
    assert!(main.contains("tauri_plugin_single_instance::init"));
    assert!(main.contains("tauri_plugin_deep_link::init"));
}

#[test]
fn desktop_files_only_with_the_desktop_target() {
    let t = tempfile::tempdir().expect("tempdir");
    let (code, v) = new_json(&t.path().join("n"), &["--targets", "web"]);
    assert_eq!(code, 0, "{v}");
    assert!(names(&v, "created")
        .iter()
        .all(|p| !p.starts_with("apps/desktop")));
}

#[test]
fn tauri_pins_are_exact_and_the_cli_links_no_tauri() {
    let toml = include_str!("../../../templates/product/apps/desktop/src-tauri/Cargo.toml.tmpl");
    for dep in [
        "tauri ",
        "tauri-build ",
        "tauri-plugin-single-instance ",
        "tauri-plugin-deep-link ",
    ] {
        let line = toml.lines().find(|l| l.starts_with(dep)).expect(dep);
        assert!(line.contains("\"=2."), "not an exact pin: {line}");
    }
    let out = std::process::Command::new(env!("CARGO"))
        .args([
            "tree",
            "-p",
            "lilith-cli",
            "--offline",
            "--prefix",
            "none",
            "-e",
            "all",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo tree");
    let tree = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && tree.contains("lilith-cli"),
        "{tree}"
    );
    assert!(
        !tree.lines().any(|l| l.starts_with("tauri")),
        "tauri in cli tree"
    );
}
