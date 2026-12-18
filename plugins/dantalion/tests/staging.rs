//! W7-03 acceptance: ingest is schema-checked (closed keys, types, sizes, names) and
//! nothing reaches the main tables without promotion by a person or a rule; rejected
//! and promoted rows stay in staging; agent-sent author names are stored hashed only.

mod common;

use common::rig;
use lilith_plugin_dantalion::{author_hash, Error, ItemSearch, Staging};
use lilith_search::{Expr, Searchable};
use serde_json::json;

fn item(id: &str, title: &str) -> serde_json::Value {
    json!({"id": id, "kind": "post", "community": "nocturne", "title": title,
           "body": "seen by the lantern agent", "author": "NocturneScout", "created": 1_790_000_100})
}

fn body(items: Vec<serde_json::Value>) -> String {
    json!({ "items": items }).to_string()
}

#[test]
fn ingest_stages_only_and_promotion_moves_rows() {
    let r = rig();
    let s = Staging(r.archive.clone());
    let out = s
        .ingest(
            "agent:t1",
            &body(vec![item("a1", "Moth swarm"), item("a2", "Owl")]),
        )
        .unwrap();
    assert_eq!((out.staged.len(), out.refused.len()), (2, 0));
    assert_eq!(
        r.archive.count(None).unwrap(),
        0,
        "nothing in the archive yet"
    );
    assert!(ItemSearch(r.archive.clone())
        .query(&Expr::parse("moth").unwrap(), 5)
        .unwrap()
        .is_empty());

    assert_eq!(s.promote(&[out.staged[0]], "owner:ada").unwrap(), 1);
    assert_eq!(
        s.promote(&[out.staged[0]], "owner:ada").unwrap(),
        0,
        "once only"
    );
    let a1 = r.archive.item("a1").unwrap().unwrap();
    assert_eq!(a1.source, "staging:owner:ada");
    assert_eq!(a1.author_hash, author_hash(Some("NocturneScout")));
    assert_eq!(
        s.reject(&[out.staged[1]], "owner:ada", "off topic")
            .unwrap(),
        1
    );
    assert_eq!(
        s.promote(&[out.staged[1]], "owner:ada").unwrap(),
        0,
        "rejected stays out"
    );
    assert_eq!(r.archive.count(None).unwrap(), 1);
    let q = "SELECT status FROM dantalion_staging ORDER BY seq";
    let st: Vec<(String,)> = r.store.read(|c| c.all(q, ())).unwrap();
    assert_eq!(
        st,
        [("promoted".into(),), ("rejected".into(),)],
        "rows kept"
    );
    let raw = "SELECT count(*) FROM dantalion_staging WHERE payload LIKE '%NocturneScout%'";
    assert_eq!(
        r.store.read(|c| c.one::<(i64,)>(raw, ())).unwrap().0,
        0,
        "name never stored"
    );
}

#[test]
fn a_rule_promotes_what_it_accepts() {
    let r = rig();
    let s = Staging(r.archive.clone());
    s.ingest(
        "agent:t1",
        &body(vec![item("a1", "Moth swarm"), item("a2", "Owl")]),
    )
    .unwrap();
    let n = s
        .promote_where("rule:moths", |i| i.title.contains("Moth"))
        .unwrap();
    assert_eq!(n, 1);
    assert!(r.archive.item("a1").unwrap().is_some() && r.archive.item("a2").unwrap().is_none());
    assert_eq!(s.pending().unwrap().len(), 1);
}

#[test]
fn bad_items_are_refused_with_index_and_reason_the_rest_stage() {
    let r = rig();
    let s = Staging(r.archive.clone());
    let mut extra = item("x1", "t");
    extra["html"] = json!("<script>");
    let bad = vec![
        item("ok1", "fine"),
        json!({"id": "x2", "kind": "post", "community": "nocturne"}),
        extra,
        json!({"id": "x 3", "kind": "post", "community": "nocturne", "created": 5}),
        json!({"id": "x4", "kind": "poll", "community": "nocturne", "created": 5}),
        json!({"id": "x5", "kind": "post", "community": "a;b", "created": 5}),
        json!({"id": "x6", "kind": "post", "community": "nocturne", "created": 5, "title": "t".repeat(301)}),
        json!("not an object"),
    ];
    let out = s.ingest("agent:t1", &body(bad)).unwrap();
    assert_eq!(out.staged.len(), 1);
    let reasons: Vec<&str> = out.refused.iter().map(|(_, r)| r.as_str()).collect();
    assert_eq!(
        out.refused.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
        [1, 2, 3, 4, 5, 6, 7]
    );
    assert!(
        reasons[0].starts_with("created") && reasons[1] == "html: unknown key",
        "{reasons:?}"
    );
}

#[test]
fn whole_bodies_are_refused_before_anything_is_written() {
    let r = rig();
    let s = Staging(r.archive.clone());
    let many = body((0..501).map(|n| item(&format!("m{n}"), "t")).collect());
    for b in [
        "{not json",
        "[]",
        r#"{"items": [], "more": 1}"#,
        many.as_str(),
    ] {
        assert!(
            matches!(s.ingest("agent:t1", b), Err(Error::Invalid(_))),
            "{b:.20}"
        );
    }
    let big = format!(r#"{{"items": [], "pad": "{}"}}"#, "x".repeat(1024 * 1024));
    assert!(matches!(s.ingest("agent:t1", &big), Err(Error::Invalid(_))));
    assert!(s.pending().unwrap().is_empty());
}
