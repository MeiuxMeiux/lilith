//! DS-74 (gaps from the DS-59 template proof): a fresh `lilith new --kit artist` builds, seeds
//! and wears the brief skin with no hand fixes. E: every preset plugin is one lilithd links (no
//! empty `id = []` feature that `seed` would die on; DS-76 linked changelog, back in the
//! preset). F: the server's `seed` also seeds
//! site/settings. G: `seed` writes the Appearance default from lilith.toml's `skin`. B: the
//! checkout's Cargo.lock is copied, and kept (never a conflict) once a build has changed it.
mod common;
use common::*;
use std::path::Path;

fn read(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[test]
fn kit_plugins_are_all_linked_by_lilithd() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    let (code, v) = new_json(&dir, &["--profile", "site", "--kit", "artist"]);
    assert_eq!(code, 0, "{v}");
    let cargo: toml::Table = read(&dir, "apps/server/Cargo.toml").parse().expect("toml");
    let f = cargo["features"].as_table().expect("features");
    let default = f["default"].as_array().expect("default");
    assert!(
        default.iter().any(|p| p.as_str() == Some("changelog")),
        "DS-76"
    );
    for id in default.iter().filter_map(|p| p.as_str()) {
        let on = f[id].as_array().expect("feature list");
        let linked = on
            .iter()
            .any(|d| d.as_str() == Some(&format!("lilithd/{id}")));
        assert!(linked, "{id} turns on no lilithd feature: seed would fail");
    }
}

#[test]
fn server_seed_seeds_settings_and_the_brief_skin() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    let (code, v) = new_json(&dir, &["--kit", "artist", "--skin", "artist-salon"]);
    assert_eq!(code, 0, "{v}");
    assert!(read(&dir, "apps/server/src/main.rs").contains("\nmod load;\n"));
    let load = read(&dir, "apps/server/src/load.rs");
    for want in [
        "lilithd::settings::seed",
        "join(\"settings\")",
        "lilithd::skin::settings",
    ] {
        assert!(load.contains(want), "load.rs lacks {want}");
    }
    assert!(read(&dir, "lilith.toml").contains("skin = \"artist-salon\""));
    let cargo = read(&dir, "apps/server/Cargo.toml");
    assert!(cargo.contains("serde_json = ") && cargo.contains("toml = "));
    for f in ["apps/server/src/main.rs", "apps/server/src/load.rs"] {
        assert!(read(&dir, f).lines().count() <= 150, "{f} over 150 lines");
    }
}

#[test]
fn checkout_lockfile_is_copied_then_kept_after_a_build() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    let (code, v) = new_json(&dir, &["--kit", "artist"]);
    assert_eq!(code, 0, "{v}");
    assert!(names(&v, "created").contains(&"Cargo.lock".to_string()));
    let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    let ours = std::fs::read_to_string(ours).expect("checkout lock");
    assert_eq!(read(&dir, "Cargo.lock"), ours);
    let built = format!("{ours}\n[[package]]\nname = \"nocturne-server\"\nversion = \"0.1.0\"\n");
    std::fs::write(dir.join("Cargo.lock"), &built).expect("build changes the lock");
    let (code, v) = new_json(&dir, &["--kit", "artist"]);
    assert_eq!(code, 0, "a built lock is no conflict: {v}");
    assert!(names(&v, "unchanged").contains(&"Cargo.lock".to_string()));
    assert_eq!(read(&dir, "Cargo.lock"), built, "the built lock is kept");
}
