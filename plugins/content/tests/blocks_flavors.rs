//! DS-24 `flavor_gallery`: picks (ids, in order) lead the strip; a pick naming no
//! flavor or a bad skin id is the placeholder; markdown and search words cover it.
use lilith_plugin_content::blocks::flavor_gallery::FlavorGallery;
use lilith_plugin_content::blocks::{lower_all, render, RenderCfg, SkinBlock as S, PLACEHOLDER};
use lilith_plugin_content::discover::text::lower as words;
use serde_json::{json, Value};

fn doc(picks: Value) -> Value {
    json!({"kind": "flavor_gallery", "title": "Flavors", "picks": picks, "flavors": [
        {"id": "dusk", "name": "Dusk", "idea": "Gold on black"},
        {"id": "ember", "name": "Ember", "note": "Warmer reds"}]})
}

#[test]
fn picks_lead_and_render_through_the_skin() {
    let b = lower_all(&[doc(json!(["ember"]))], &RenderCfg::default());
    let S::Flavors(g) = &b[0] else {
        panic!("{b:?}")
    };
    assert_eq!(g.items[0].id, "ember");
    assert!(g.items[0].pick && !g.items[1].pick);
    let h = render(&[doc(json!(["ember"]))], &RenderCfg::default());
    assert!(
        h.contains("data-island=\"flavors\"") && h.contains("/?skin=dusk"),
        "{h}"
    );
}

#[test]
fn unknown_pick_or_bad_id_is_the_placeholder() {
    let cfg = RenderCfg::default();
    assert!(render(&[doc(json!(["nope"]))], &cfg).contains(PLACEHOLDER));
    let bad = json!({"kind": "flavor_gallery", "flavors": [{"id": "Bad Id", "name": "X"}]});
    assert!(render(&[bad], &cfg).contains(PLACEHOLDER));
}

#[test]
fn markdown_and_words() {
    let d = [doc(json!([]))];
    let g: FlavorGallery = serde_json::from_value(d[0].clone()).unwrap();
    let md = g.markdown();
    assert!(
        md.contains("## Flavors") && md.contains("- Dusk — Gold on black"),
        "{md}"
    );
    let w = words(&d);
    assert!(w.contains("Ember") && w.contains("Warmer reds"), "{w}");
}
