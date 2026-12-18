//! W6-07f links block through portable: export/import keeps the JSON byte-stable, the
//! Markdown beside it is readable, and the Nocturne fixture's contact page carries one.

mod common;

use std::path::Path;

use common::port::{doc, install, put};
use lilith_plugin_content::discover::body;
use lilith_plugin_content::portable::fixture::{convert, docs};
use lilith_plugin_content::{render, RenderCfg};
use serde_json::{json, Value};

#[test]
fn export_import_round_trip_is_byte_stable() {
    let tmp = tempfile::tempdir().unwrap();
    let body = json!([{"kind": "links", "title": "Night [sky]", "items": [
        {"label": "Moon *phases*", "href": "https://example.org/moon", "note": "A (short) guide"},
        {"label": "Docs", "href": "/docs"}]}]);
    let d = doc(
        "01NOCLINKS",
        "page",
        "",
        "sky",
        "published",
        0,
        body.clone(),
    );
    put(&tmp.path().join("src"), "sky", &d);
    let a = install();
    let r = a.port.import(&tmp.path().join("src")).unwrap();
    assert!(r.conflicts.is_empty() && r.refused.is_empty(), "{r:?}");
    a.port.export(&tmp.path().join("out")).unwrap();
    let first = std::fs::read(tmp.path().join("out/sky.json")).unwrap();
    let json_out: Value = serde_json::from_slice(&first).unwrap();
    assert_eq!(
        json_out["body"], body,
        "JSON export keeps the block exactly"
    );
    let md = std::fs::read_to_string(tmp.path().join("out/sky.md")).unwrap();
    assert!(md.contains("## Night \\[sky\\]\n\n- [Moon \\*phases\\*](https://example.org/moon) — A \\(short\\) guide\n- [Docs](/docs)"), "{md}");

    let b = install();
    let r = b.port.import(&tmp.path().join("out")).unwrap();
    assert_eq!(r.added.len(), 1, "{r:?}");
    let blocks = b.revs.history("01NOCLINKS").unwrap().pop().unwrap().blocks;
    assert_eq!(Value::Array(blocks), body);
    b.port.export(&tmp.path().join("again")).unwrap();
    let second = std::fs::read(tmp.path().join("again/sky.json")).unwrap();
    assert_eq!(first, second, "second export is byte-identical");
}

#[test]
fn nocturne_contact_page_has_a_links_block_that_renders() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne");
    let all = docs(&root).unwrap();
    let contact = all.iter().find(|d| d.slug == "contact").unwrap();
    let links = contact.body.iter().find(|b| b["kind"] == "links").unwrap();
    assert_eq!(links["title"], "Elsewhere");
    assert_eq!(links["items"].as_array().unwrap().len(), 3);
    assert!(links["items"][1].get("note").is_none(), "no note = no key");

    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("nocturne");
    assert_eq!(convert(&root, &dest).unwrap(), 6);
    let md = std::fs::read_to_string(dest.join("contact.md")).unwrap();
    assert!(md.contains("## Elsewhere\n\n- [Community forum](https://forum.example.org/nocturne) — Questions, tips and late-night setups."), "{md}");
    let a = install();
    a.port.import(&dest).unwrap();
    let (_, blocks) = a
        .store
        .read(|c| Ok(body(c, "fixture-contact")))
        .unwrap()
        .unwrap()
        .unwrap();
    let html = render(&blocks, &RenderCfg::default());
    assert!(
        html.contains("<nav class=\"li-links\" aria-label=\"Elsewhere\"><h2>Elsewhere</h2>"),
        "{html}"
    );
    assert!(
        html.contains(
            "href=\"https://status.example.net/\" rel=\"noopener nofollow ugc\">Status page</a>"
        ),
        "{html}"
    );
}
