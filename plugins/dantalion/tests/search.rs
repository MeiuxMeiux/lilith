//! FTS5 over items under the plugin wall: the index follows upserts through triggers,
//! user text is quoted (no FTS syntax), remove drops one derived row, rebuild restores.

mod common;

use common::{corpus, pace, post, rig, Mem, T0};
use lilith_plugin_dantalion::{ItemSearch, RawItem};
use lilith_search::{Expr, Searchable};

fn seeded() -> (common::Rig, std::sync::Arc<Mem>) {
    let r = rig();
    r.watches().add("nocturne", T0, "mem", "").unwrap();
    r.watches().add("moths", T0, "mem", "").unwrap();
    let mut items = corpus("nocturne");
    items.push(RawItem {
        id: "m1".into(),
        title: "Moth census".into(),
        ..post(1, "moths")
    });
    let src = Mem::new("mem", items);
    r.worker(pace(), src.clone()).run(100).unwrap();
    (r, src)
}

fn q(s: &str) -> Expr {
    Expr::parse(s).unwrap()
}

#[test]
fn search_finds_ranks_and_filters_by_community() {
    let (r, _) = seeded();
    let hits = ItemSearch(r.archive.clone())
        .query(&q("moth trail"), 50)
        .unwrap();
    assert_eq!(hits.len(), 6, "the six comments");
    assert!(hits
        .iter()
        .all(|h| h.kind == "dantalion" && h.url.starts_with("/p/dantalion/c/")));
    assert!(
        !hits[0].title.is_empty(),
        "a comment's title falls back to its body"
    );
    let census = r
        .archive
        .search(&q("census"), Some("nocturne"), 10)
        .unwrap();
    assert!(census.is_empty());
    let census = r.archive.search(&q("census"), None, 10).unwrap();
    assert_eq!(census[0].id, "m1");
}

#[test]
fn fts_syntax_in_user_text_is_literal() {
    let (r, _) = seeded();
    let s = ItemSearch(r.archive.clone());
    for text in ["lantern OR moth", "NEAR(lantern", "lan*", "\"lantern"] {
        assert!(s.query(&q(text), 50).is_ok(), "{text}");
    }
    assert!(
        s.query(&q("lan*"), 50).unwrap().is_empty(),
        "no prefix query"
    );
}

#[test]
fn an_upsert_reindexes_and_a_tombstone_keeps_the_old_body() {
    let (r, src) = seeded();
    let s = ItemSearch(r.archive.clone());
    {
        let mut items = src.items.lock().unwrap();
        let p3 = items.iter_mut().find(|i| i.id == "p3").unwrap();
        p3.body = "now about the velvet owl".into();
        let p4 = items.iter_mut().find(|i| i.id == "p4").unwrap();
        p4.body = "[deleted]".into();
    }
    r.advance(pace().refresh_ms);
    r.watches().add("nocturne", T0 - 1, "mem", "").unwrap();
    r.worker(pace(), src).run(100).unwrap();
    assert_eq!(s.query(&q("velvet owl"), 10).unwrap()[0].id, "p3");
    let p4 = r.archive.item("p4").unwrap().unwrap();
    assert!(p4.body.contains("post number 4"), "{p4:?}");
}

#[test]
fn remove_drops_the_derived_row_and_rebuild_restores_it() {
    let (r, _) = seeded();
    let s = ItemSearch(r.archive.clone());
    s.remove("m1").unwrap();
    assert!(s.query(&q("census"), 10).unwrap().is_empty());
    assert!(r.archive.item("m1").unwrap().is_some(), "the item stays");
    let mut sink = Vec::new();
    s.rebuild(&mut sink).unwrap();
    assert_eq!(sink[0].rows, 17);
    assert_eq!(s.query(&q("census"), 10).unwrap().len(), 1);
}
