//! DS-89: a site page's `coin` block gets its coin's public face from the real store
//! (columns included) only while the coin plugin is on; off or an unknown slug renders
//! nothing. The page never carries the key id or the token's vault name. DS-90: a served
//! page runs the fill, so a published coin block shows its face at its URL.
#![cfg(all(feature = "coin", feature = "content"))]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_coin::{Coin, Coins, TOKEN};
use lilith_plugin_content::{Kind, Revisions, Tree};
use lilith_skin::render::coin::CoinBlock;
use lilith_skin::render::{Block, Page};
use lilith_store::PluginStore;
use lilithd::wire::coin::fill::{fill_page, TAG};
use lilithd::wire::coin::PREFIX;

fn coin_block(slug: &str) -> Block {
    Block::Coin(CoinBlock {
        slug: slug.into(),
        title: Some("Scan".into()),
        coin: None,
    })
}

fn page() -> Page {
    Page {
        path: "/coin".into(),
        blocks: vec![
            coin_block("brass"),
            Block::Columns {
                columns: vec![vec![coin_block("brass"), coin_block("ghost")]],
            },
        ],
        ..Page::default()
    }
}

fn html(p: &Page) -> String {
    p.blocks.iter().map(Block::html).collect()
}

/// Store the `brass` coin (enabling the plugin migrates its tables), then turn it off.
fn seed(st: &lilithd::state::AppState) {
    st.plugins.enable("coin").unwrap();
    let svc = Coins::new(
        PluginStore::new(st.store.clone(), PREFIX)
            .unwrap()
            .with_audit(Arc::new(|_, _| Ok(()))),
        Arc::new(|| 0),
    );
    let coin = Coin {
        slug: "brass".into(),
        label: "Nocturne brass coin".into(),
        provider: "https://coins.nocturne.example".into(),
        key_id: 4242,
        key_slug: "noct".into(),
        token: Some(TOKEN.into()),
        front: Some("/p/media/front.webp".into()),
        back: None,
        destination: "https://nocturne.example/listen".into(),
        shown: true,
    };
    svc.put("test", &coin).unwrap();
    st.plugins.disable("coin").unwrap();
}

#[tokio::test]
async fn a_served_page_shows_its_coin_face() {
    let r = rig::rig();
    let st = &r.booted.state;
    seed(st);
    st.plugins.enable("content").unwrap();
    st.plugins.enable("coin").unwrap();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(st.store.clone(), clock.clone());
    let id = tree.create(None, Kind::Page, "coin", "Coin").unwrap().id;
    let blocks = [serde_json::json!({"kind": "coin", "slug": "brass", "title": "Scan"})];
    Revisions::new(st.store.clone(), clock)
        .save(&id, &blocks, "owner")
        .unwrap();
    tree.publish(&id).unwrap();
    let (code, _, h) = r.call("GET", "/coin", None, false, None).await;
    assert_eq!(code, 200, "{h}");
    assert!(h.contains("<section class=\"li-coin\""), "{h}");
    assert!(h.contains("Nocturne brass coin"), "{h}");
    assert!(!h.contains("4242") && !h.contains(TOKEN), "{h}");
    assert!(
        lilith_skin::render::BASE_CSS.contains(".li-coin {"),
        "styled"
    );
}

#[test]
fn coin_block_shows_the_public_face_only_while_the_plugin_is_on() {
    let r = rig::rig();
    let st = &r.booted.state;
    seed(st);

    // Off: no face anywhere, nothing rendered, the page still tagged.
    let mut off = page();
    fill_page(&st.store, &st.plugins, &mut off);
    assert!(!html(&off).contains("li-coin"), "{}", html(&off));
    assert!(off.tags.iter().any(|t| t == TAG));

    st.plugins.enable("coin").unwrap();
    let mut on = page();
    assert!(fill_page(&st.store, &st.plugins, &mut on), "faces changed");
    let h = html(&on);
    assert_eq!(h.matches("<section class=\"li-coin\"").count(), 2, "{h}");
    assert!(h.contains("Nocturne brass coin"), "{h}");
    assert!(
        h.contains("href=\"https://coins.nocturne.example/noct\""),
        "{h}"
    );
    assert!(h.contains("src=\"/p/media/front.webp\""), "{h}");
    for secret in ["4242", TOKEN, "nocturne.example/listen"] {
        assert!(!h.contains(secret), "{secret} leaked: {h}");
    }
    // The unknown slug in the column renders nothing.
    let Block::Columns { columns } = &on.blocks[1] else {
        panic!("columns")
    };
    assert!(matches!(&columns[0][1], Block::Coin(c) if c.coin.is_none()));
    // Same faces again: no re-publish needed.
    assert!(!fill_page(&st.store, &st.plugins, &mut page()));
}
