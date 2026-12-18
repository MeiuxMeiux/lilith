//! DS-45: `[motion_preset]` in skin.toml picks heading chains, reveal kind, stagger and the
//! page transition by tokens. Unknown effects, over-long or repeated chains and out-of-range
//! timings are refused; no table = neutral; the compiled sheet carries the custom properties.
mod common;
use common::{fonts, repo};
use lilith_skin::{Compiled, Pack};
use std::{collections::BTreeMap, fs};

const FIXTURE: &str = "crates/lilith-skin/tests/fixtures/product/nocturne-night";

fn pack(extra: &str) -> Result<Pack, lilith_skin::SkinError> {
    let src = repo().join(FIXTURE);
    let toml = fs::read_to_string(src.join("skin.toml")).unwrap();
    let css = fs::read(src.join("tokens.css")).unwrap();
    let f = vec![
        ("skin.toml".into(), format!("{toml}{extra}").into_bytes()),
        ("tokens.css".into(), css),
    ];
    Pack::from_files(f, &fonts())
}

fn refused(body: &str, why: &str) {
    let e = pack(&format!("\n[motion_preset]\n{body}\n"))
        .unwrap_err()
        .to_string();
    assert!(e.contains(why), "{body}: {e}");
}

#[test]
fn no_table_is_neutral_and_manifest_unchanged() {
    let p = pack("").unwrap();
    assert_eq!(p.motion.heading, "");
    assert_eq!(
        (p.motion.reveal.as_str(), p.motion.stagger_ms),
        ("rise", 70)
    );
    assert_eq!(p.motion.transition, None);
    assert_eq!(p.manifest.motion, "lively");
}

#[test]
fn preset_parses_and_keeps_the_manifest() {
    let p = pack("\n[motion_preset]\nheading = \"wipe+dust\"\nsubheading = \"wipe\"\nreveal = \"fade\"\nstagger_ms = 90\ntransition = 600\n").unwrap();
    assert_eq!(
        (p.motion.heading.as_str(), p.motion.subheading.as_str()),
        ("wipe+dust", "wipe")
    );
    assert_eq!(
        (
            p.motion.reveal.as_str(),
            p.motion.stagger_ms,
            p.motion.transition
        ),
        ("fade", 90, Some(600))
    );
    assert_eq!(
        p.manifest,
        pack("").unwrap().manifest,
        "layout, fonts, level all kept"
    );
}

#[test]
fn refuses_unknown_effects_long_chains_and_bad_values() {
    refused("heading = \"name\"", "unknown effect 'name'");
    refused("subheading = \"wipe+\"", "unknown effect ''");
    refused("heading = \"type+wipe+glitch+dust\"", "max 3");
    refused("heading = \"wipe+wipe\"", "repeated");
    refused("reveal = \"spin\"", "rise|fade|none");
    refused("stagger_ms = 401", "stagger_ms max");
    refused("transition = 1400", "transition max 600");
    refused("speed = 2", "unknown field");
}

#[test]
fn compiled_sheet_carries_the_preset_tokens() {
    let base = pack("").unwrap();
    let p = pack("\n[motion_preset]\nheading = \"scramble\"\nstagger_ms = 60\ntransition = 200\n")
        .unwrap();
    let c = Compiled::build(&base, &p, &BTreeMap::new()).unwrap();
    assert!(c.css.starts_with(p.css.trim_end()), "skin css first");
    for want in [
        "--li-fx-heading:\"scramble\"",
        "--li-stagger:60ms",
        "--li-motion-page:200ms",
    ] {
        assert!(c.css.contains(want), "{want} in {}", c.css);
    }
    assert!(!c.css.contains("--li-fx-subheading") && !c.css.contains("--li-reveal"));
    let n = Compiled::build(&base, &base, &BTreeMap::new()).unwrap();
    assert_eq!(n.css, base.css, "a neutral preset adds no bytes");
}
