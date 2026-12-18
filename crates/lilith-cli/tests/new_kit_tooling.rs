//! DS-75 (gaps C, D, I from the DS-59 template proof): a fresh `lilith new --kit artist` has
//! `just ui` (server organ), `just ui-sweep` and `just lighthouse` (kit: scripts/uitest +
//! scripts/lighthouse, product-neutral: binary from lilith.toml), playwright-core pinned to
//! lilith e2e's version; shell entry points are executable; a re-run writes nothing.
mod common;
use common::*;
use std::path::Path;

const FILES: &[&str] = &[
    "ops/just/uitest.just",
    "scripts/uitest/package.json",
    "scripts/uitest/package-lock.json",
    "scripts/uitest/fixture.sh",
    "scripts/uitest/matrix.mjs",
    "scripts/uitest/lib.mjs",
    "scripts/uitest/probes.mjs",
    "scripts/uitest/known.mjs",
    "scripts/uitest/flows/README.md",
    "scripts/lighthouse/run.sh",
    "scripts/lighthouse/lh.mjs",
    "scripts/lighthouse/budget.mjs",
    "scripts/lighthouse/budget.json",
    "scripts/lighthouse/proxy.mjs",
];

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn e2e_playwright() -> String {
    let p = concat!(env!("CARGO_MANIFEST_DIR"), "/../../e2e/package.json");
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(p).expect("e2e")).expect("e2e package.json");
    v["devDependencies"]["@playwright/test"]
        .as_str()
        .expect("pin")
        .into()
}

#[test]
fn artist_kit_ships_ui_sweep_and_lighthouse_and_reruns_clean() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    let (code, v) = new_json(&dir, &["--profile", "site", "--kit", "artist"]);
    assert_eq!(code, 0, "{v}");
    let created = names(&v, "created");
    for f in FILES {
        assert!(created.contains(&f.to_string()), "{f} not created");
    }
    let just = read(&dir, "justfile");
    assert!(just.contains("import? 'ops/just/uitest.just'"), "{just}");
    let ui = read(&dir, "ops/just/uitest.just");
    assert!(ui.contains("\nui-sweep *args:") && ui.contains("\nlighthouse *args:"));
    assert!(
        read(&dir, "ops/just/server.just").contains("\nui build=\"yes\":"),
        "gap C"
    );
    for sh in ["scripts/uitest/fixture.sh", "scripts/lighthouse/run.sh"] {
        use std::os::unix::fs::PermissionsExt;
        let m = std::fs::metadata(dir.join(sh))
            .expect(sh)
            .permissions()
            .mode();
        assert!(m & 0o111 != 0, "{sh} not executable");
    }
    let pin = e2e_playwright();
    let pkg: serde_json::Value =
        serde_json::from_str(&read(&dir, "scripts/uitest/package.json")).expect("json");
    assert_eq!(
        pkg["dependencies"]["playwright-core"],
        pin.as_str(),
        "gap I"
    );
    let lock: serde_json::Value =
        serde_json::from_str(&read(&dir, "scripts/uitest/package-lock.json")).expect("json");
    assert_eq!(
        lock["packages"]["node_modules/playwright-core"]["version"],
        pin.as_str()
    );
    for f in FILES.iter().filter(|f| f.starts_with("scripts/")) {
        assert!(
            !read(&dir, f).contains("{{fill:"),
            "{f}: `kit check` would list it"
        );
    }
    let fx = read(&dir, "scripts/uitest/fixture.sh");
    assert!(
        fx.contains("lilith.toml") && !fx.contains("nocturne-server"),
        "binary from lilith.toml"
    );

    let (code, v) = new_json(&dir, &["--profile", "site", "--kit", "artist"]);
    assert_eq!(code, 0, "{v}");
    assert!(names(&v, "created").is_empty(), "re-run created: {v}");
}
