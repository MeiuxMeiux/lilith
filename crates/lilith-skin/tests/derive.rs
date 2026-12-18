//! derive(): golden palettes (byte-stable), typed errors, zero nudges for passing seeds,
//! and a derived palette loads as a real skin pack. Regenerate: LILITH_WRITE_GOLDEN=1.
mod common;
use lilith_skin::{derive, DeriveError, Level, Mode, Pack, TOKENS};
use std::{fs, path::PathBuf};

const SETS: &[(&str, &[&str])] = &[
    ("nocturne", &["#7c5cff", "#1b1830"]),
    ("ember", &["#FF7A3D", "#2a2320", "#5fd39a", "#f06677"]),
    ("tide", &["#1f9bb8", "#e8f1f2", "#2e8b57"]),
    ("lamp", &["#ffd60a", "#101010"]),
    ("grey", &["#808080", "#808080"]),
    ("rose", &["#d6336c", "#f8f0f3", "#40c057", "#e03131"]),
    ("ink", &["#0033cc", "#f2f2f2"]),
];

fn render(seeds: &[&str], mode: Mode, level: Level) -> String {
    let d = derive(seeds, mode, level).unwrap();
    let mut s = format!(
        "# seeds {} mode {mode:?} level {level:?}\n",
        seeds.join(" ")
    );
    s.push_str(&d.css());
    s.push_str(&format!("# nudges {}\n", d.nudges.len()));
    for n in &d.nudges {
        s.push_str(&format!("{n}\n"));
    }
    s
}

fn golden(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/golden/derive/{name}.txt"))
}

#[test]
fn golden_palettes_are_byte_stable() {
    let write = std::env::var_os("LILITH_WRITE_GOLDEN").is_some();
    for (name, seeds) in SETS {
        for mode in [Mode::Dark, Mode::Light] {
            let mut out = String::new();
            for level in [Level::Aa, Level::Aaa] {
                out.push_str(&render(seeds, mode, level));
            }
            assert_eq!(
                out,
                render(seeds, mode, Level::Aa) + &render(seeds, mode, Level::Aaa)
            );
            let file = golden(&format!("{name}-{}", format!("{mode:?}").to_lowercase()));
            if write {
                fs::write(&file, &out).unwrap();
            }
            let want = fs::read_to_string(&file).unwrap_or_default();
            assert_eq!(out, want, "golden {} drifted", file.display());
        }
    }
}

#[test]
fn every_token_of_the_closed_set_is_returned() {
    let d = derive(&["#7c5cff", "#1b1830"], Mode::Dark, Level::Aa).unwrap();
    let keys: Vec<_> = d.tokens.keys().copied().collect();
    let mut want = TOKENS.to_vec();
    want.sort();
    assert_eq!(keys, want);
    assert!(d
        .tokens
        .values()
        .all(|v| v.len() == 7 && v == &v.to_lowercase()));
}

#[test]
fn bad_input_is_a_typed_error() {
    let e = |s: &[&str]| derive(s, Mode::Dark, Level::Aa).unwrap_err();
    assert_eq!(e(&["#7c5cff"]), DeriveError::SeedCount(1));
    assert_eq!(e(&[]), DeriveError::SeedCount(0));
    assert_eq!(e(&["#000000"; 5]), DeriveError::SeedCount(5));
    for bad in ["7c5cff", "#7c5", "#7c5cfg", "red", "#7c5cff;}", ""] {
        let got = e(&["#101010", bad]);
        assert_eq!(
            got,
            DeriveError::BadSeed {
                index: 1,
                value: bad.into()
            }
        );
    }
}

#[test]
fn a_seed_that_already_passes_gets_zero_nudges() {
    let d = derive(&["#9d8cff", "#1b1830"], Mode::Dark, Level::Aa).unwrap();
    assert!(d.nudges.is_empty(), "{:?}", d.nudges);
    assert_eq!(d.tokens["accent"], "#9d8cff");
    assert_eq!(d.tokens["accent-text"], "#9d8cff");
    let l = derive(
        &["#3b2db3", "#f2f0fa", "#1d6b3a", "#b3261e"],
        Mode::Light,
        Level::Aa,
    )
    .unwrap();
    assert!(l.nudges.is_empty(), "{:?}", l.nudges);
    assert_eq!(l.tokens["ok"], "#1d6b3a");
}

#[test]
fn a_failing_seed_is_nudged_and_the_move_is_listed() {
    let d = derive(&["#3b2db3", "#1b1830"], Mode::Dark, Level::Aa).unwrap();
    assert_eq!(d.tokens["accent"], "#3b2db3", "accent fill keeps the seed");
    let n = d.nudges.iter().find(|n| n.token == "accent-text").unwrap();
    let line = n.to_string();
    assert!(
        line.starts_with("token accent-text lightened L 0."),
        "{line}"
    );
    assert!(line.contains("to reach 4.5:1 against bg"), "{line}");
}

#[test]
fn derived_palette_loads_as_a_skin_pack() {
    let skin = fs::read(common::repo().join("skins/nocturne/skin.toml")).unwrap();
    for mode in [Mode::Dark, Mode::Light] {
        let d = derive(&["#7c5cff", "#1b1830"], mode, Level::Aaa).unwrap();
        let css = format!(":root {{\n{}}}\n", d.css());
        let files = vec![
            ("skin.toml".into(), skin.clone()),
            ("tokens.css".into(), css.into()),
        ];
        let pack = Pack::from_files(files, &common::fonts()).unwrap();
        assert_eq!(pack.tokens["accent"], d.tokens["accent"]);
    }
}
