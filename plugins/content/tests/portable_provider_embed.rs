//! An imported page whose `embed` block is a known provider's share URL keeps it as an
//! embed even when the import-time config enables no provider, so the page lowers the
//! same as a `mix_list` card for that URL: a facade once the provider is enabled, a plain
//! link while it is off. An unknown host is still neutralized to a link at import.

mod common;

use common::port::{doc, install, put};
use lilith_plugin_content::{render, RenderCfg};
use serde_json::json;

const SC: &str = "https://soundcloud.com/nocturne/night-set-01";

fn on() -> RenderCfg {
    RenderCfg {
        embed_providers: vec!["soundcloud".into()],
        ..Default::default()
    }
}

#[test]
fn provider_embed_survives_import_and_matches_the_mix_card() {
    let tmp = tempfile::tempdir().unwrap();
    let (a, dir) = (install(), tmp.path().join("site"));
    let home = json!([
        {"kind": "embed", "url": SC, "title": "Night set"},
        {"kind": "embed", "url": "https://elsewhere.example/v/x1", "title": "Other"}
    ]);
    let mixes = json!([{"kind": "mix_list", "mixes": [{"title": "Night set", "url": SC}]}]);
    put(
        &dir,
        "home",
        &doc("01NOCHOME", "page", "", "home", "published", 0, home),
    );
    put(
        &dir,
        "mixes",
        &doc("01NOCMIX", "page", "", "mixes", "published", 1, mixes),
    );
    a.port.import(&dir).unwrap();
    let body = |id| a.revs.history(id).unwrap().pop().unwrap().blocks;
    let (home, mixes) = (body("01NOCHOME"), body("01NOCMIX"));
    assert_eq!(home[0]["kind"], "embed", "provider URL kept: {home:?}");
    assert_eq!(home[1]["kind"], "cta", "unknown host -> link at import");

    let page = render(&home, &on());
    let media = "data-provider=\"soundcloud\" data-media=\"";
    assert!(page.contains("data-island=\"embed\""), "{page}");
    assert!(page.contains(media), "{page}");
    assert!(
        render(&mixes, &on()).contains(media),
        "mix card is a facade too"
    );

    let off = render(&home, &RenderCfg::default());
    assert!(
        !off.contains("data-provider") && off.contains("li-cta"),
        "{off}"
    );
    assert!(!off.contains("<iframe"), "{off}");
}
