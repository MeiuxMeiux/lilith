//! DS-48: slots are escaped, unknown slots are empty, fonts come only from the caller,
//! output is capped at the fixed sizes, nothing is fetched, the cache keys by content.

use std::collections::BTreeMap;

use lilith_poster::{fill, slots_for, Posters, RenderError, Renderer, Size, DEFAULT, MAX_SVG};

const FONT: &[u8] = include_bytes!("../../lilith-echo/fonts/atkinson-hyperlegible-700.ttf");

fn m(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
    kv.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn dims(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    let n = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().unwrap());
    (n(16), n(20))
}

fn nocturne() -> BTreeMap<String, String> {
    m(&[
        ("kicker", "LIVE"),
        ("headline", "Nocturne Late Session"),
        ("date", "Sat 12 Dec 2026"),
        ("time", "22:00"),
        ("info", "nocturne.test/events"),
        ("footer", "Nocturne"),
        ("bg", "#14121a"),
        ("text", "#f2eef8"),
        ("muted", "#a9a2b8"),
        ("accent", "#b48cff"),
    ])
}

#[test]
fn slots_are_escaped() {
    let out = fill("<t a=\"{{x}}\">{{x}}</t>", &m(&[("x", "<b>\"&'</b>")]));
    assert_eq!(
        out,
        "<t a=\"&lt;b&gt;&quot;&amp;&#39;&lt;/b&gt;\">&lt;b&gt;&quot;&amp;&#39;&lt;/b&gt;</t>"
    );
}

#[test]
fn unknown_slot_is_empty_and_bad_names_stay() {
    assert_eq!(fill("a{{nope}}b", &m(&[])), "ab");
    assert_eq!(fill("{{Bad}} {{x", &m(&[("x", "1")])), "{{Bad}} {{x");
}

#[test]
fn fonts_only_from_the_caller() {
    assert_eq!(Renderer::new(&[]).faces(), 0, "no system font scan");
    let r = Renderer::new(&[FONT.to_vec(), b"not a font".to_vec()]);
    assert_eq!(r.faces(), 1);
    assert_eq!(r.family(), "Atkinson Hyperlegible");
}

#[test]
fn every_size_renders_at_its_pixels() {
    let r = Renderer::new(&[FONT.to_vec()]);
    for z in Size::ALL {
        let png = r
            .png(&fill(DEFAULT, &slots_for(z, &nocturne())), z)
            .unwrap();
        assert_eq!(dims(&png), z.px(), "{}", z.as_str());
        assert_eq!(Size::parse(z.as_str()), Some(z));
    }
    assert_eq!(Size::parse("huge"), None);
}

#[test]
fn input_is_capped() {
    let big = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\">{}</svg>",
        " ".repeat(MAX_SVG)
    );
    let e = Renderer::new(&[]).png(&big, Size::Feed).unwrap_err();
    assert_eq!(e, RenderError::TooLarge("svg"));
}

#[test]
fn image_hrefs_fetch_nothing() {
    let r = Renderer::new(&[]);
    let base = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\">\
                <rect width=\"10\" height=\"10\" fill=\"#123456\"/>";
    let plain = r.png(&format!("{base}</svg>"), Size::Feed).unwrap();
    let img = "<image href=\"https://example.invalid/a.png\" width=\"10\" height=\"10\"/>\
               <image href=\"file:///etc/hostname\" width=\"10\" height=\"10\"/>";
    let with = r.png(&format!("{base}{img}</svg>"), Size::Feed).unwrap();
    assert_eq!(plain, with, "hrefs resolve to nothing");
}

#[test]
fn qr_slot_draws_a_code() {
    let mut c = nocturne();
    assert_eq!(slots_for(Size::Feed, &c)["qr_on"], "0");
    c.insert("qr".into(), "https://nocturne.test/events".into());
    let s = slots_for(Size::Feed, &c);
    assert_eq!(s["qr_on"], "1");
    assert!(s["qr_d"].starts_with('M'));
}

#[test]
fn cache_keys_by_content() {
    let p = Posters::new(Renderer::new(&[FONT.to_vec()]));
    let (k1, a) = p.png(DEFAULT, Size::Feed, &nocturne()).unwrap();
    let (k2, b) = p.png(DEFAULT, Size::Feed, &nocturne()).unwrap();
    assert_eq!((k1.clone(), p.renders()), (k2, 1));
    assert_eq!(a, b);
    let mut edited = nocturne();
    edited.insert("time".into(), "23:00".into());
    let (k3, _) = p.png(DEFAULT, Size::Feed, &edited).unwrap();
    assert_ne!(k1, k3, "an edit re-renders");
    assert_eq!(p.renders(), 2);
    p.png(DEFAULT, Size::Story, &edited).unwrap();
    assert_eq!(p.renders(), 3, "each size is its own entry");
}
