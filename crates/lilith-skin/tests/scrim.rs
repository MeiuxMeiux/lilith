//! --li-scrim (W4-03): in the closed set, derived past bg away from text so --li-text on it
//! meets the asked level, required of every skin, and set in both variants of each shipped skin.
mod common;
use common::*;
use lilith_skin::{derive, Level, Mode, Pack, SkinError, PAIRS, TOKENS};
use std::fs;

fn lum(hex: &str) -> f64 {
    let ch = |i: usize| {
        let v = u8::from_str_radix(&hex[i..i + 2], 16).unwrap() as f64 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(1) + 0.7152 * ch(3) + 0.0722 * ch(5)
}

fn ratio(a: &str, b: &str) -> f64 {
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[test]
fn scrim_is_in_the_closed_set_and_checked_against_text() {
    assert!(TOKENS.contains(&"scrim"));
    assert!(PAIRS.contains(&("text", "scrim")));
}

#[test]
fn derived_scrim_sits_past_bg_and_text_reads_on_it() {
    for seeds in [
        &["#7c5cff", "#1b1830"][..],
        &["#808080", "#808080"],
        &["#ffd60a", "#101010"],
    ] {
        for (mode, level) in [(Mode::Dark, Level::Aa), (Mode::Light, Level::Aaa)] {
            let t = derive(seeds, mode, level).unwrap().tokens;
            let (s, bg, text) = (&t["scrim"], &t["bg"], &t["text"]);
            assert!(
                ratio(text, s) >= level.min(),
                "{seeds:?} {mode:?}: {text} on {s}"
            );
            assert!(
                ratio(text, s) >= ratio(text, bg),
                "scrim no closer to text than bg"
            );
        }
    }
}

#[test]
fn a_skin_without_scrim_is_rejected() {
    let t = tempfile::tempdir().unwrap();
    let d = skin(t.path(), "paper", &[]);
    let css = fs::read_to_string(d.join("tokens.css")).unwrap();
    let cut: String = css
        .lines()
        .filter(|l| !l.trim().starts_with("--li-scrim:"))
        .map(|l| format!("{l}\n"))
        .collect();
    fs::write(d.join("tokens.css"), cut).unwrap();
    let e = Pack::load(&d, &fonts()).unwrap_err();
    assert_eq!(e, SkinError::MissingToken("--li-scrim".into()));
}

#[test]
fn every_shipped_skin_sets_scrim_in_both_variants() {
    for e in fs::read_dir(repo().join("skins")).unwrap() {
        let p = e.unwrap().path();
        if !p.is_dir() {
            continue;
        }
        let css = fs::read_to_string(p.join("tokens.css")).unwrap();
        let n = css
            .lines()
            .filter(|l| l.trim().starts_with("--li-scrim:"))
            .count();
        assert_eq!(n, 2, "{p:?}: dark + light scrim");
    }
}
