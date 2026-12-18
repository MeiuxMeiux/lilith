//! DS-07: layout variants are server-side templates chosen by token; default = PAGE_TEMPLATE.
mod common;
use common::{fonts, repo};
use lilith_skin::layout::{Header, Hero, Rhythm};
use lilith_skin::render::PAGE_TEMPLATE;
use lilith_skin::{Layout, Pack};

#[test]
fn shipped_packs_keep_the_default_template_byte_for_byte() {
    for id in [
        "vesper",
        "high-contrast",
        "ivory-serif",
        "obsidian-gold",
        "paper",
        "velvet",
    ] {
        let p = Pack::load(&repo().join("skins").join(id), &fonts()).unwrap();
        assert!(p.manifest.layout.is_default(), "{id}");
        assert_eq!(p.manifest.layout.page_template(), PAGE_TEMPLATE, "{id}");
        assert_eq!(p.manifest.layout.css(), "", "{id}");
        let toml = toml::to_string(&p.manifest).unwrap();
        assert!(
            !toml.contains("layout") && !toml.contains("[[font]]"),
            "{toml}"
        );
    }
}

#[test]
fn a_chosen_layout_stamps_fixed_tokens_on_body_only() {
    let l = Layout {
        header: Header::Sticky,
        hero: Hero::Split,
        rhythm: Rhythm::Tight,
    };
    let t = l.page_template();
    let body = "<body data-li-header=\"sticky\" data-li-hero=\"split\" data-li-rhythm=\"tight\">";
    assert_eq!(t, PAGE_TEMPLATE.replacen("<body>", body, 1));
    let css = l.css();
    for sel in [
        "[data-li-header=\"sticky\"]",
        "[data-li-hero=\"split\"]",
        "[data-li-rhythm=\"tight\"]",
    ] {
        assert!(css.contains(sel), "{sel}");
    }
    assert!(!css.contains("100vw") && !css.lines().any(|l| l.trim_start().starts_with("--li-")));
    let one = Layout {
        hero: Hero::FullBleed,
        ..Layout::default()
    };
    assert!(one
        .page_template()
        .contains("data-li-header=\"bar\" data-li-hero=\"full-bleed\""));
    assert!(
        one.css().starts_with("[data-li-hero=\"full-bleed\"]") && one.css().lines().count() == 1
    );
}

#[test]
fn unknown_layout_keys_and_values_are_refused() {
    for bad in ["header = \"marquee\"", "hero = \"<script>\"", "columns = 3"] {
        let r: Result<Layout, _> = toml::from_str(bad);
        assert!(r.is_err(), "{bad}");
    }
    let l: Layout = toml::from_str("rhythm = \"airy\"").unwrap();
    assert_eq!(
        l,
        Layout {
            rhythm: Rhythm::Airy,
            ..Layout::default()
        }
    );
}

#[test]
fn skins_check_passes_on_the_fixture_product_dir() {
    let out = std::process::Command::new(repo().join("skins/check.sh"))
        .arg(repo().join("crates/lilith-skin/tests/fixtures/product"))
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("data ok ("), "{text}");
}
