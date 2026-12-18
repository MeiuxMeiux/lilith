//! DD-42: a pack's `[art]` slots become `--li-art-*` vars with same-origin versioned URLs;
//! only listed images are servable (with their mime), and a bad slot fails the pack load.
mod common;
use common::{fonts, repo};
use lilith_skin::render::{art_asset, art_vars};
use lilith_skin::Pack;
use std::fs;

const FIXTURE: &str = "crates/lilith-skin/tests/fixtures/product/nocturne-night";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";
const WEBP: &[u8] = b"RIFF\0\0\0\0WEBPVP8 x";

fn pack(extra: &str, assets: &[(&str, &[u8])]) -> Result<Pack, String> {
    let src = repo().join(FIXTURE);
    let toml = fs::read_to_string(src.join("skin.toml")).unwrap();
    let mut f = vec![
        ("skin.toml".into(), format!("{toml}{extra}").into_bytes()),
        (
            "tokens.css".into(),
            fs::read(src.join("tokens.css")).unwrap(),
        ),
    ];
    f.extend(
        assets
            .iter()
            .map(|(n, b)| (format!("assets/{n}"), b.to_vec())),
    );
    Pack::from_files(f, &fonts()).map_err(|e| e.to_string())
}

type Assets = &'static [(&'static str, &'static [u8])];

const ART: &str = "\n[art]\nheader = \"assets/art/top.webp\"\nhero = \"assets/hero.png\"\n";

#[test]
fn art_slots_become_versioned_vars() {
    let p = pack(ART, &[("art/top.webp", WEBP), ("hero.png", PNG)]).unwrap();
    let css = art_vars(&p, |b| format!("{}", b.len()));
    assert_eq!(
        css,
        ":root{--li-art-header:url(\"/assets/skin/nocturne-night/art/top.webp?v=17\");\
         --li-art-hero:url(\"/assets/skin/nocturne-night/hero.png?v=12\");}\n"
    );
    assert_eq!(art_asset(&p, "hero.png"), Some((PNG, "image/png")));
    assert_eq!(art_asset(&p, "art/top.webp"), Some((WEBP, "image/webp")));
}

#[test]
fn only_listed_art_is_servable() {
    let p = pack(
        ART,
        &[("art/top.webp", WEBP), ("hero.png", PNG), ("x.png", PNG)],
    )
    .unwrap();
    for bad in ["x.png", "../hero.png", "hero.png/..", "", "art"] {
        assert_eq!(art_asset(&p, bad), None, "{bad}");
    }
    let none = pack("", &[("hero.png", PNG)]).unwrap();
    assert_eq!(art_vars(&none, |_| "v".into()), "");
    assert_eq!(art_asset(&none, "hero.png"), None);
}

#[test]
fn bad_art_slots_fail_the_load() {
    let cases: [(&str, Assets, &str); 4] = [
        (
            "header = \"assets/a.gif\"",
            &[("a.gif", PNG)],
            "must be assets/",
        ),
        ("header = \"a.png\"", &[("a.png", PNG)], "must be assets/"),
        ("hero = \"assets/a.png\"", &[], "missing"),
        (
            "empty = \"assets/a.png\"",
            &[("a.png", WEBP)],
            "does not match",
        ),
    ];
    for (line, assets, want) in cases {
        let e = pack(&format!("\n[art]\n{line}\n"), assets).unwrap_err();
        assert!(e.contains(want), "{line}: {e}");
    }
    let e = pack("\n[art]\nlogo = \"assets/a.png\"\n", &[("a.png", PNG)]).unwrap_err();
    assert!(e.contains("logo"), "{e}");
}
