//! Card: escaping, content hash, skin palette, 1200x630 PNG, cache by hash, OgImage.

use std::collections::BTreeMap;
use std::sync::Arc;

use lilith_echo::card::{esc, wrap};
use lilith_echo::{CardInput, Cards, EchoOg, Palette};
use lilith_skin::render::{OgImage, Page};

fn input(title: &str) -> CardInput {
    CardInput {
        title: title.into(),
        site: "Nocturne".into(),
        byline: "By the Nocturne team".into(),
        path: "/notes/first".into(),
        palette: Palette::default(),
    }
}

fn png_size(b: &[u8]) -> (u32, u32) {
    assert_eq!(&b[..8], b"\x89PNG\r\n\x1a\n");
    let be = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    (be(16), be(20))
}

#[test]
fn text_is_escaped_in_the_svg() {
    let svg = input("<script>&\"'</script>").svg();
    assert!(!svg.contains("<script>"));
    assert!(svg.contains("&lt;script&gt;&amp;&quot;&#39;&lt;/script&gt;"));
    assert_eq!(esc("a\u{0}b"), "a b");
}

#[test]
fn wrap_caps_lines_and_marks_overflow() {
    let w = wrap("one two three four five six seven eight nine ten", 10, 2);
    assert_eq!(w.len(), 2);
    assert!(w[1].ends_with('…'));
    assert_eq!(wrap("short", 10, 3), ["short"]);
}

#[test]
fn hash_covers_every_input() {
    let a = input("Moonrise");
    assert_eq!(a.key(), input("Moonrise").key());
    assert_eq!(a.key().len(), 32);
    let mut b = a.clone();
    b.palette.accent = "#000000".into();
    assert_ne!(a.key(), b.key());
    let mut c = a.clone();
    c.path = "/other".into();
    assert_ne!(a.key(), c.key());
}

#[test]
fn palette_reads_skin_tokens_and_rejects_non_hex() {
    let t: BTreeMap<String, String> = [("bg", "#1D0A12"), ("accent", "red"), ("text", "#f6e6ea")]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let p = Palette::from_tokens(&t);
    assert_eq!(p.bg, "#1d0a12");
    assert_eq!(p.text, "#f6e6ea");
    assert_eq!(p.accent, Palette::default().accent);
}

#[test]
fn png_is_1200x630_deterministic_and_cached() {
    let cards = Cards::default();
    let k = cards.register(input("Moonrise over the harbour"));
    let first = cards.png(&k).unwrap().unwrap();
    assert_eq!(png_size(&first), (1200, 630));
    assert_eq!(cards.renders(), 1);
    let again = cards.png(&k).unwrap().unwrap();
    assert!(
        Arc::ptr_eq(&first, &again),
        "second call is the cached bytes"
    );
    assert_eq!(cards.renders(), 1);
    let fresh = Cards::default();
    fresh.register(input("Moonrise over the harbour"));
    assert_eq!(
        *fresh.png(&k).unwrap().unwrap(),
        *first,
        "same inputs = same bytes"
    );
    assert_eq!(cards.png("0".repeat(32).as_str()).unwrap(), None);
}

#[test]
fn text_actually_draws_with_the_vendored_fonts() {
    assert_eq!(lilith_echo::render::Renderer::default().faces(), 2);
    let cards = Cards::default();
    let with = cards.register(input("Moonrise"));
    let mut blank = input("");
    blank.site = String::new();
    blank.byline = String::new();
    let without = cards.register(blank);
    assert_ne!(cards.png(&with).unwrap(), cards.png(&without).unwrap());
}

#[test]
fn og_image_registers_the_page_card() {
    let og = EchoOg {
        cards: Arc::new(Cards::default()),
        site: "Nocturne".into(),
        palette: Palette::default(),
        live: None,
    };
    let page = Page {
        path: "/notes/first".into(),
        title: "First note".into(),
        description: "A quiet start".into(),
        ..Page::default()
    };
    let url = og.og_image(&page).unwrap();
    let hash = url
        .strip_prefix("/p/echo/og/")
        .unwrap()
        .strip_suffix(".png")
        .unwrap();
    assert_eq!(og.cards.input(hash).unwrap().title, "First note");
    assert_eq!(og.og_image(&page).unwrap(), url, "stable URL");
    let off = EchoOg {
        live: Some(Arc::new(|| false)),
        ..og
    };
    assert_eq!(off.og_image(&page), None, "echo off: no og:image");
}
