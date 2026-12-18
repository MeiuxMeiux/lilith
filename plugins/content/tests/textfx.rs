//! W4-08b text_fx block: lowering to the skin, escaping, unknown-effect fallback, chain and
//! text caps, seed type, and the portable round-trip (JSON exact, Markdown a plain heading).

mod common;

use common::port::{doc, install, put};
use lilith_plugin_content::blocks::{lower_all, SkinBlock as S, PLACEHOLDER};
use lilith_plugin_content::{render, RenderCfg};
use serde_json::{json, Value};

fn one(v: Value) -> String {
    render(&[v], &RenderCfg::default())
}

fn lowered(v: Value) -> S {
    lower_all(&[v], &RenderCfg::default()).remove(0)
}

#[test]
fn lowers_to_skin_textfx_with_normalized_chain() {
    let b = lowered(
        json!({"kind": "text_fx", "text": "Nocturne", "effect": " Type + DUST ", "seed": 7}),
    );
    let want = S::TextFx {
        text: "Nocturne".into(),
        effect: "type+dust".into(),
        seed: Some(7),
        level: 2,
    };
    assert_eq!(b, want);
    assert_eq!(
        one(
            json!({"kind": "text_fx", "text": "Nocturne", "effect": "type+dust", "seed": 7, "level": 1})
        ),
        "<li-textfx data-island=\"textfx\" effect=\"type+dust\" seed=\"7\"><h1>Nocturne</h1></li-textfx>"
    );
    assert_eq!(
        one(json!({"kind": "text_fx", "text": "Dusk", "effect": "glitch", "level": 9})),
        "<li-textfx data-island=\"textfx\" effect=\"glitch\"><h6>Dusk</h6></li-textfx>"
    );
}

#[test]
fn every_shipped_effect_is_allowed() {
    for e in [
        "type", "scramble", "cascade", "wipe", "dissolve", "glitch", "dust",
    ] {
        let h = one(json!({"kind": "text_fx", "text": "x", "effect": e}));
        assert!(
            h.starts_with(&format!(
                "<li-textfx data-island=\"textfx\" effect=\"{e}\">"
            )),
            "{h}"
        );
    }
}

#[test]
fn script_in_text_and_effect_is_escaped_or_dropped() {
    let h = one(json!({"kind": "text_fx", "text": "<script>alert(1)</script>", "effect": "type"}));
    assert_eq!(
        h,
        "<li-textfx data-island=\"textfx\" effect=\"type\"><h2>&lt;script&gt;alert(1)&lt;/script&gt;</h2></li-textfx>"
    );
    let h = one(json!({"kind": "text_fx", "text": "Hi", "effect": "type\"><script>x</script>"}));
    assert_eq!(h, "<h2>Hi</h2>");
    assert!(!h.contains("<script"));
}

#[test]
fn unknown_effect_or_bad_chain_falls_back_to_plain_heading() {
    for e in [
        "sparkle",
        "type+sparkle",
        "",
        "type+",
        "type+type",
        "type+wipe+glitch+dust",
    ] {
        let b = lowered(json!({"kind": "text_fx", "text": "Moon", "effect": e, "level": 3}));
        assert_eq!(
            b,
            S::Heading {
                level: 3,
                text: "Moon".into()
            },
            "effect {e:?}"
        );
    }
    let ok = lowered(json!({"kind": "text_fx", "text": "Moon", "effect": "type+wipe+dust"}));
    assert!(matches!(ok, S::TextFx { .. }), "3 parts allowed: {ok:?}");
}

#[test]
fn text_over_cap_renders_plain_and_keeps_every_word() {
    let long = "a".repeat(281);
    let h = one(json!({"kind": "text_fx", "text": long, "effect": "type"}));
    assert_eq!(h, format!("<h2>{long}</h2>"));
    let max = "é".repeat(280);
    assert!(
        one(json!({"kind": "text_fx", "text": max, "effect": "type"})).starts_with("<li-textfx")
    );
}

#[test]
fn seed_must_be_an_integer() {
    for seed in [json!("7"), json!(-1), json!(1.5), json!(u64::MAX)] {
        let h = one(json!({"kind": "text_fx", "text": "x", "effect": "type", "seed": seed}));
        assert!(h.contains(PLACEHOLDER), "{seed}: {h}");
    }
}

#[test]
fn portable_round_trip_keeps_block_and_text() {
    let tmp = tempfile::tempdir().unwrap();
    let block = json!({"kind": "text_fx", "text": "Moon <rise>", "effect": "cascade+dust", "seed": 42, "level": 2});
    let body = json!([block]);
    put(
        &tmp.path().join("src"),
        "rise",
        &doc(
            "01NOCRISE",
            "page",
            "",
            "rise",
            "published",
            0,
            body.clone(),
        ),
    );
    let a = install();
    let r = a.port.import(&tmp.path().join("src")).unwrap();
    assert!(r.conflicts.is_empty() && r.refused.is_empty(), "{r:?}");
    a.port.export(&tmp.path().join("out")).unwrap();
    let json_out: Value =
        serde_json::from_slice(&std::fs::read(tmp.path().join("out/rise.json")).unwrap()).unwrap();
    assert_eq!(
        json_out["body"], body,
        "JSON export keeps the block exactly"
    );
    let md = std::fs::read_to_string(tmp.path().join("out/rise.md")).unwrap();
    assert!(md.contains("### Moon <rise>"), "{md}");
    let b = install();
    let r = b.port.import(&tmp.path().join("out")).unwrap();
    assert_eq!(r.added.len(), 1, "{r:?}");
    let blocks = b.revs.history("01NOCRISE").unwrap().pop().unwrap().blocks;
    assert_eq!(Value::Array(blocks), body);
}
