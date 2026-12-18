//! W4-08b skin `TextFx`: the real text stays in an `<hN>` inside `<li-textfx>`; the skin
//! re-checks effect, chain and text caps itself (defence in depth) and escapes everything.

use lilith_skin::render::{Block, TEXTFX_EFFECTS, TEXTFX_MAX_CHAIN, TEXTFX_MAX_TEXT};

fn fx(text: &str, effect: &str, seed: Option<u32>, level: u8) -> String {
    Block::TextFx {
        text: text.into(),
        effect: effect.into(),
        seed,
        level,
    }
    .html()
}

#[test]
fn renders_element_around_real_heading() {
    assert_eq!(
        fx("Nocturne", "wipe+dust", Some(3), 2),
        "<li-textfx data-island=\"textfx\" effect=\"wipe+dust\" seed=\"3\"><h2>Nocturne</h2></li-textfx>"
    );
    assert_eq!(
        fx("N", "type", None, 0),
        "<li-textfx data-island=\"textfx\" effect=\"type\"><h1>N</h1></li-textfx>"
    );
}

#[test]
fn escapes_text_and_drops_hostile_effect() {
    let h = fx("<script>x</script>\"'", "dissolve", None, 3);
    assert!(
        h.contains("<h3>&lt;script&gt;x&lt;/script&gt;&quot;&#x27;</h3>"),
        "{h}"
    );
    assert_eq!(fx("Hi", "type\" onload=\"x", None, 2), "<h2>Hi</h2>");
    assert_eq!(fx("Hi", "<script>", None, 2), "<h2>Hi</h2>");
}

#[test]
fn effect_validation_matches_the_allowlist() {
    assert_eq!(TEXTFX_EFFECTS.len(), 7);
    assert_eq!(TEXTFX_MAX_CHAIN, 3);
    assert_eq!(
        Block::textfx_effect("Scramble + Glitch").as_deref(),
        Some("scramble+glitch")
    );
    for bad in [
        "",
        "+",
        "nope",
        "type+type",
        "type+wipe+glitch+dust",
        "type++dust",
    ] {
        assert_eq!(Block::textfx_effect(bad), None, "{bad:?}");
    }
}

#[test]
fn over_long_or_blank_text_renders_plain() {
    let long = "z".repeat(TEXTFX_MAX_TEXT + 1);
    assert_eq!(fx(&long, "type", None, 2), format!("<h2>{long}</h2>"));
    assert_eq!(fx("  ", "type", None, 2), "<h2>  </h2>");
}

#[test]
fn live_textfx_is_an_island_plain_fallback_is_not() {
    let b = |effect: &str| Block::TextFx {
        text: "a".into(),
        effect: effect.into(),
        seed: None,
        level: 2,
    };
    assert!(b("type").has_island());
    assert!(!b("sparkle").has_island());
}
