//! `lilith plugin new` (card P4-07): the scaffold renders the committed golden plugin,
//! that plugin compiles and passes the contract, and the scaffolder refuses bad input.

mod contract;
/// The golden scaffold for the fixture id, compiled here as a module.
#[path = "fixtures/scaffold/nocturne-notes/src/lib.rs"]
mod nocturne_notes;
#[allow(dead_code)]
#[path = "../../lilith-cli/src/plugin_new.rs"]
mod plugin_new;

use std::path::Path;
use std::sync::Arc;

use plugin_new::{render, scaffold, valid_id, Error};

const ID: &str = "nocturne-notes";
const GOLDEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/scaffold/nocturne-notes"
);

#[test]
fn render_matches_the_golden_scaffold() {
    for (rel, text) in render(ID).unwrap() {
        let golden = std::fs::read_to_string(Path::new(GOLDEN).join(rel)).unwrap();
        assert_eq!(
            text, golden,
            "{rel} drifted from templates/plugin; re-scaffold the fixture"
        );
        assert!(!text.contains("{{"), "{rel}: unfilled placeholder");
    }
}

#[test]
fn scaffolded_plugin_passes_the_contract() {
    let f = contract::run(Arc::new(nocturne_notes::NocturneNotes), &["/hello"]);
    assert!(f.is_empty(), "{f:#?}");
}

#[test]
fn scaffold_writes_every_file_into_a_new_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("plugins").join(ID);
    let made = scaffold(ID, &dir).unwrap();
    assert_eq!(made.len(), plugin_new::FILES.len());
    for (rel, text) in render(ID).unwrap() {
        assert_eq!(
            std::fs::read_to_string(dir.join(rel)).unwrap(),
            text,
            "{rel}"
        );
    }
}

#[test]
fn existing_dir_is_refused_and_untouched() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join(ID);
    scaffold(ID, &dir).unwrap();
    let lib = dir.join("src/lib.rs");
    std::fs::write(&lib, "// my edits").unwrap();
    assert!(matches!(scaffold(ID, &dir), Err(Error::Exists(_))));
    assert_eq!(std::fs::read_to_string(&lib).unwrap(), "// my edits");

    let empty = tmp.path().join("empty");
    std::fs::create_dir(&empty).unwrap();
    let err = scaffold(ID, &empty).unwrap_err();
    assert!(err.to_string().contains("refusing to overwrite"), "{err}");
    assert_eq!(std::fs::read_dir(&empty).unwrap().count(), 0);
}

#[test]
fn invalid_ids_are_refused_before_any_write() {
    let tmp = tempfile::tempdir().unwrap();
    for id in [
        "",
        "Nocturne",
        "9notes",
        "notes-",
        "no--tes",
        "no_tes",
        "a/b",
        &"n".repeat(49),
    ] {
        let dir = tmp.path().join("x");
        assert!(matches!(scaffold(id, &dir), Err(Error::BadId(_))), "{id:?}");
        assert!(!dir.exists(), "{id:?} wrote {dir:?}");
    }
}

#[test]
fn id_rule_matches_the_sdk_manifest() {
    let ids = [
        "nocturne-notes",
        "n",
        "n0-1",
        "Nocturne",
        "-n",
        "n-",
        "n--x",
        "n.x",
        "né",
    ];
    for id in ids
        .iter()
        .map(|s| s.to_string())
        .chain(["n".repeat(48), "n".repeat(49)])
    {
        let toml = format!(
            "id = {id:?}\nname = \"N\"\nversion = \"1\"\napi = \"1.0\"\nkind = \"feature\"\n"
        );
        let sdk = lilith_sdk::Manifest::parse(&toml).is_ok();
        assert_eq!(valid_id(&id), sdk, "{id:?}: cli and sdk disagree");
    }
}
