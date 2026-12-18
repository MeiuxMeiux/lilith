//! DS-53: a site's `pages/*.toml` seeded through `seed_site` (fixture convert -> import),
//! the path a product server's `seed` takes. A home `embed` block and a `mix_list` card
//! with the same provider share URL lower to the same facade once the provider is on,
//! and the embed is a plain link (the no-JS / provider-off fallback) while it is off.

mod common;

use std::fs;

use common::port::install;
use lilith_plugin_content::portable::seed_site;
use lilith_plugin_content::{render, RenderCfg};
use lilith_store::params;

const SC: &str = "https://soundcloud.com/nocturne/night-set-01";

fn page(slug: &str, block: &str) -> String {
    format!("slug = \"{slug}\"\ntitle = \"{slug}\"\nsummary = \"s\"\n\n{block}")
}

fn body(a: &common::port::Install, slug: &str) -> Vec<serde_json::Value> {
    let sql = format!("SELECT id FROM content_nodes WHERE slug = '{slug}'");
    let (id,): (String,) = a.store.read(|c| c.one(&sql, params![])).unwrap();
    a.revs.history(&id).unwrap().pop().unwrap().blocks
}

#[test]
fn seeded_home_embed_is_the_same_facade_as_the_mix_card() {
    let tmp = tempfile::tempdir().unwrap();
    let (a, site) = (install(), tmp.path().join("site"));
    fs::create_dir_all(site.join("pages")).unwrap();
    let embed = format!(
        "[[blocks]]\nkind = \"hero\"\nheading = \"Nocturne\"\nbody = \"b\"\n\n\
         [[blocks]]\nkind = \"embed\"\ntitle = \"Night set\"\nurl = \"{SC}\"\n"
    );
    let mixes = format!(
        "[[blocks]]\nkind = \"mix_list\"\ntitle = \"Mixes\"\n\n\
         [[blocks.mixes]]\ntitle = \"Night set\"\nurl = \"{SC}\"\n"
    );
    fs::write(site.join("pages/home.toml"), page("home", &embed)).unwrap();
    fs::write(site.join("pages/mixes.toml"), page("mixes", &mixes)).unwrap();
    let out = seed_site(&a.port, &site, &tmp.path().join("import"), false).unwrap();
    assert!(out.starts_with("site: 2 added"), "{out}");

    let (home, mixes) = (body(&a, "home"), body(&a, "mixes"));
    assert_eq!(
        home[1]["kind"], "embed",
        "provider URL kept at seed: {home:?}"
    );
    let on = RenderCfg {
        embed_providers: vec!["soundcloud".into()],
        ..Default::default()
    };
    let (h, m) = (render(&home, &on), render(&mixes, &on));
    let media = "data-provider=\"soundcloud\" data-media=\"nocturne/night-set-01\"";
    assert!(
        h.contains("data-island=\"embed\"") && h.contains(media),
        "{h}"
    );
    assert!(m.contains(media), "{m}");
    assert!(
        !h.contains("li-cta") && !h.contains("soundcloud.com"),
        "{h}"
    );

    let off = render(&home, &RenderCfg::default());
    assert!(off.contains("li-cta") && off.contains(SC), "{off}");
    assert!(!off.contains("data-island=\"embed\""), "{off}");
}
