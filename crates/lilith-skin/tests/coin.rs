//! DS-89 coin block: the public face only (label, link, faces), escaped; nothing at all
//! until the host fills the face (coin plugin off, or an unknown slug); unsafe faces or
//! links are dropped, and no key id or token field exists to render.
use lilith_skin::render::coin::{CoinBlock, CoinFace};
use lilith_skin::render::Block;

fn face() -> CoinFace {
    CoinFace {
        label: "Tour <coin>".into(),
        link: "https://go.example/abc".into(),
        front: Some("/p/media/front.webp".into()),
        back: Some("/p/media/back.webp".into()),
    }
}

fn html(coin: Option<CoinFace>) -> String {
    Block::Coin(CoinBlock {
        slug: "tour".into(),
        title: Some("Scan me".into()),
        coin,
    })
    .html()
}

#[test]
fn unfilled_renders_nothing() {
    assert_eq!(html(None), "");
}

#[test]
fn filled_shows_the_public_face() {
    let h = html(Some(face()));
    assert!(h.starts_with("<section class=\"li-coin\""), "{h}");
    assert!(h.contains("<h2>Scan me</h2>"), "{h}");
    assert!(h.contains("Tour &lt;coin&gt;"), "{h}");
    assert!(!h.contains("<coin>"), "{h}");
    assert!(h.contains("href=\"https://go.example/abc\""), "{h}");
    assert!(h.contains(">go.example/abc</a>"), "{h}");
    assert!(h.contains("src=\"/p/media/front.webp\""), "{h}");
    assert!(h.contains("src=\"/p/media/back.webp\""), "{h}");
    assert!(!h.contains("style="), "{h}");
}

#[test]
fn unsafe_faces_and_links_drop() {
    let mut f = face();
    f.front = Some("https://evil.example/x.png".into());
    f.back = Some("javascript:alert(1)".into());
    f.link = "javascript:alert(1)".into();
    let h = html(Some(f));
    assert!(!h.contains("evil.example"), "{h}");
    assert!(!h.contains("javascript:"), "{h}");
    assert!(!h.contains("<img"), "{h}");
    assert!(h.contains("Tour &lt;coin&gt;"), "{h}");
}

#[test]
fn stored_shape_has_no_secret_fields() {
    let v = serde_json::to_value(Block::Coin(CoinBlock {
        slug: "tour".into(),
        title: None,
        coin: Some(face()),
    }))
    .unwrap();
    let s = v.to_string();
    for k in ["key_id", "key_slug", "token", "provider", "destination"] {
        assert!(!s.contains(k), "{k} in {s}");
    }
    assert_eq!(v["kind"], "coin");
}
