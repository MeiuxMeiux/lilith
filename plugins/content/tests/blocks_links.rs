//! W6-07f links block: lowering to the skin, malformed or over-cap -> placeholder (never
//! truncated), hrefs judged by the skin guard only, search words, Markdown golden.

use lilith_plugin_content::blocks::{lower_all, SkinBlock as S, SkinLinkItem, PLACEHOLDER};
use lilith_plugin_content::discover::text;
use lilith_plugin_content::{render, ContentBlock, RenderCfg};
use serde_json::{json, Value};

fn lowered(v: Value) -> S {
    lower_all(&[v], &RenderCfg::default()).remove(0)
}

fn placeholder() -> S {
    S::Paragraph {
        text: PLACEHOLDER.into(),
    }
}

fn item(label: &str, href: &str, note: Option<&str>) -> SkinLinkItem {
    SkinLinkItem {
        label: label.into(),
        href: href.into(),
        note: note.map(Into::into),
    }
}

fn md(v: Value) -> String {
    match ContentBlock::parse(&v).unwrap() {
        ContentBlock::Links(l) => l.markdown(),
        b => panic!("not links: {b:?}"),
    }
}

#[test]
fn lowers_one_to_one_to_skin_links() {
    let b = json!({"kind": "links", "title": "Elsewhere", "items": [
        {"label": "Forum", "href": "https://forum.example.org/", "note": "Tips"},
        {"label": "Docs", "href": "/docs"}]});
    let want = S::Links {
        title: Some("Elsewhere".into()),
        items: vec![
            item("Forum", "https://forum.example.org/", Some("Tips")),
            item("Docs", "/docs", None),
        ],
    };
    assert_eq!(lowered(b.clone()), want);
    let parsed = ContentBlock::parse(&b).unwrap();
    let again = ContentBlock::parse(&serde_json::to_value(&parsed).unwrap());
    assert_eq!(again, Some(parsed), "serde round trip");
    let h = render(&[b], &RenderCfg::default());
    assert!(
        h.starts_with("<nav class=\"li-links\" aria-label=\"Elsewhere\">"),
        "{h}"
    );
    assert!(
        h.contains("href=\"/docs\" rel=\"noopener\">Docs</a>"),
        "{h}"
    );
    let untitled = lowered(json!({"kind": "links", "items": []}));
    assert_eq!(
        untitled,
        S::Links {
            title: None,
            items: vec![]
        }
    );
}

#[test]
fn malformed_or_over_cap_is_the_placeholder() {
    let ok = json!({"label": "x", "href": "/x"});
    let many: Vec<Value> = (0..65).map(|_| ok.clone()).collect();
    let max: Vec<Value> = (0..64).map(|_| ok.clone()).collect();
    for bad in [
        json!({"kind": "links", "items": [{"href": "/x"}]}),
        json!({"kind": "links", "items": [{"label": "x"}]}),
        json!({"kind": "links", "items": {"label": "x", "href": "/x"}}),
        json!({"kind": "links", "items": "nope"}),
        json!({"kind": "links"}),
        json!({"kind": "links", "items": many}),
        json!({"kind": "links", "items": [{"label": "  ", "href": "/x"}]}),
        json!({"kind": "links", "title": "t".repeat(81), "items": []}),
        json!({"kind": "links", "items": [{"label": "l".repeat(81), "href": "/x"}]}),
        json!({"kind": "links", "items": [{"label": "x", "href": "/x", "note": "n".repeat(141)}]}),
    ] {
        assert_eq!(lowered(bad.clone()), placeholder(), "{bad}");
        let h = render(std::slice::from_ref(&bad), &RenderCfg::default());
        assert_eq!(h, format!("<p>{PLACEHOLDER}</p>"), "{bad}");
    }
    let full = lowered(json!({"kind": "links", "items": max}));
    assert!(matches!(full, S::Links { ref items, .. } if items.len() == 64));
}

#[test]
fn refused_href_is_dropped_by_the_skin_not_here() {
    let b = json!({"kind": "links", "items": [
        {"label": "Bad", "href": "javascript:alert(1)"},
        {"label": "Good", "href": "https://example.net/"}]});
    assert!(matches!(lowered(b.clone()), S::Links { ref items, .. } if items.len() == 2));
    let h = render(std::slice::from_ref(&b), &RenderCfg::default());
    assert!(
        !h.contains("javascript") && !h.contains("Bad") && h.contains("Good"),
        "{h}"
    );
    assert_eq!(md(b), "- [Good](https://example.net/)");
}

#[test]
fn search_text_has_title_labels_notes_not_hrefs() {
    let b = json!({"kind": "links", "title": "Elsewhere", "items": [
        {"label": "Forum", "href": "https://secret-host.example.org/", "note": "Late tips"},
        {"label": "Docs", "href": "/hidden-path"}]});
    let t = text::lower(&[b]);
    assert_eq!(t, "Elsewhere Forum Late tips Docs");
}

#[test]
fn markdown_matches_golden_with_escaping() {
    let b = json!({"kind": "links", "title": "Links [*all*]", "items": [
        {"label": "a [b] (c) *d* _e_", "href": "https://example.com/x_(y)", "note": "see [here](x) *now*"},
        {"label": "Plain", "href": "/docs", "note": ""},
        {"label": "Two\nlines", "href": "mailto:hi@example.org"}]});
    let got = md(b) + "\n";
    let path = format!("{}/tests/golden/links.md", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&path, &got).unwrap();
    }
    assert_eq!(got, std::fs::read_to_string(&path).unwrap());
    let many: Vec<Value> = (0..65)
        .map(|_| json!({"label": "x", "href": "/x"}))
        .collect();
    assert_eq!(md(json!({"kind": "links", "items": many})), PLACEHOLDER);
}
