//! W6-01b: the renderer is tokens + li-* only. Its kit copies match ui/kit and the default
//! skin byte for byte; its own files hold no raw colour literal, no inline script or
//! style, no native select/checkbox/radio; every command main.js invokes is granted.

use std::path::{Path, PathBuf};

use crate::colour_scan::raw_colours;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn renderer(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../renderer")
        .join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// The renderer's own files (kit/ holds the copies; the skin file is the one token file).
const OWN: [&str; 3] = ["index.html", "assets/style.css", "assets/main.js"];

/// (renderer copy, repo source). Refresh: `cp <source> apps/client/renderer/<copy>`.
const KIT: [(&str, &str); 4] = [
    ("kit/li-kit.js", "ui/kit/dist/li-kit.js"),
    ("kit/tokens.css", "ui/kit/tokens/tokens.css"),
    ("kit/base.css", "ui/kit/tokens/base.css"),
    ("kit/skin.css", "skins/vesper/tokens.css"),
];

#[test]
fn kit_copies_match_their_sources() {
    for (copy, src) in KIT {
        let want = std::fs::read(root().join(src)).unwrap();
        assert!(
            renderer(copy).as_bytes() == want,
            "{copy} drifted: cp {src} apps/client/renderer/{copy}"
        );
    }
}

#[test]
fn renderer_has_no_raw_colours() {
    for f in OWN {
        let hits = raw_colours(&renderer(f), f.ends_with(".css"));
        assert!(
            hits.is_empty(),
            "{f}: raw colour literal(s) {hits:?}; use var(--li-*)"
        );
    }
}

#[test]
fn renderer_has_no_inline_script_style_or_native_controls() {
    let html = renderer("index.html").to_ascii_lowercase();
    for bad in [
        "<style",
        "style=",
        "<select",
        "\"checkbox\"",
        "\"radio\"",
        "javascript:",
    ] {
        assert!(!html.contains(bad), "index.html contains {bad}");
    }
    for tag in html.split("<script").skip(1) {
        let open = tag.split('>').next().unwrap();
        assert!(open.contains(" src="), "inline <script> in index.html");
    }
    let attrs = html
        .split(|c: char| c.is_whitespace())
        .filter(|t| t.starts_with("on"));
    assert_eq!(
        attrs.filter(|t| t.contains('=')).count(),
        0,
        "inline on* handler"
    );
    assert!(html.contains("<li-input") && html.contains("<li-button"));
    assert!(html.contains("kit/li-kit.js") && html.contains("kit/skin.css"));
}

#[test]
fn every_invoked_command_is_granted() {
    let js = renderer("assets/main.js");
    let caps = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities/main.json"),
    )
    .unwrap();
    let grants = meiux_shell::build::grants(&caps);
    let invoked: Vec<&str> = js
        .split("invoke('")
        .skip(1)
        .filter_map(|s| s.split('\'').next())
        .collect();
    for want in ["open_external", "update_status", "save_diagnostics"] {
        assert!(invoked.contains(&want), "main.js never invokes {want}");
    }
    for cmd in invoked {
        let grant = cmd.replace('_', "-");
        assert!(
            grants.contains(&grant.as_str()),
            "{cmd} invoked but not granted"
        );
    }
}

/// SEC2-C3: the native dialog may offer "replace?", but staging never replaces; a typed
/// `exists` must read as "pick a new name", not a raw error code.
#[test]
fn exists_error_tells_the_user_to_pick_a_new_name() {
    let js = renderer("assets/main.js");
    let line = js
        .lines()
        .find(|l| l.trim_start().starts_with("exists:"))
        .expect("main.js maps the `exists` save error");
    assert!(line.contains("pick a new name"), "{line}");
    assert!(line.contains("Nothing was replaced"), "{line}");
    assert!(js.contains("out.textContent = saveError(e);"));
}
