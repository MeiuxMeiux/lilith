//! Blocks render through the skin: every kind, unknown/malformed -> placeholder,
//! embed allowlist + typed frame, column depth cap. Golden: tests/golden/blocks.html.

use lilith_plugin_content::blocks::{embed, embed_host, Embed, MAX_DEPTH, PLACEHOLDER};
use lilith_plugin_content::{render, RenderCfg};
use serde_json::{json, Value};

fn cfg() -> RenderCfg {
    RenderCfg {
        embed_hosts: vec!["video.nocturne.test".into()],
        ..Default::default()
    }
}

fn one(v: Value) -> String {
    render(&[v], &cfg())
}

#[test]
fn every_kind_renders() {
    let doc = vec![
        json!({"kind": "rich_text", "spans": [{"text": "Night "}, {"text": "falls", "marks": ["bold", {"link": {"href": "/a"}}]}]}),
        json!({"kind": "heading", "level": 2, "text": "Nocturne"}),
        json!({"kind": "image", "src": "/m/moon.webp", "alt": "Moon"}),
        json!({"kind": "gallery", "images": [{"src": "/m/a.webp"}, {"src": "/m/b.webp", "alt": "B"}]}),
        json!({"kind": "hero", "title": "Welcome", "text": "Hello", "cta": {"label": "Go", "href": "/start"}}),
        json!({"kind": "cta", "label": "Buy", "href": "https://nocturne.test/buy"}),
        json!({"kind": "embed", "url": "https://video.nocturne.test/v/1", "title": "Trailer"}),
        json!({"kind": "code", "lang": "rust", "code": "fn main() {}"}),
        json!({"kind": "quote", "text": "Quiet", "cite": "Owl"}),
        json!({"kind": "list", "ordered": true, "items": ["one", "two"]}),
        json!({"kind": "columns", "columns": [[{"kind": "heading", "level": 3, "text": "L"}], [{"kind": "quote", "text": "R"}]]}),
        json!({"kind": "plugin", "name": "poll", "text": "Vote"}),
    ];
    let html = render(&doc, &cfg());
    assert!(!html.contains(PLACEHOLDER));
    // Golden: one line per block, exact and deterministic.
    let lines: Vec<String> = doc.iter().map(|v| one(v.clone())).collect();
    let got = lines.join("\n") + "\n";
    assert_eq!(got.replace('\n', ""), html);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/blocks.html");
    assert_eq!(got, std::fs::read_to_string(path).unwrap());
}

#[test]
fn unknown_kind_renders_safe_placeholder() {
    let want = format!("<p>{PLACEHOLDER}</p>");
    assert_eq!(
        one(json!({"kind": "<script>alert(1)</script>", "html": "<b>x</b>"})),
        want
    );
    assert_eq!(one(json!({"kind": "marquee", "text": "<b>hi</b>"})), want);
    // A known kind with the wrong shape, and non-objects, are placeholders too.
    assert_eq!(one(json!({"kind": "heading", "level": "big"})), want);
    assert_eq!(one(json!("<img src=x onerror=alert(1)>")), want);
    assert_eq!(one(json!(null)), want);
}

#[test]
fn embed_allowlist() {
    let c = cfg();
    assert_eq!(
        embed("https://VIDEO.nocturne.test/x", &c),
        Embed::Allowed("video.nocturne.test".into())
    );
    assert_eq!(
        embed("https://video.nocturne.test:443/x", &c),
        Embed::Allowed("video.nocturne.test".into())
    );
    for bad in [
        "http://video.nocturne.test/x",
        "https://evil.test/video.nocturne.test",
        "https://video.nocturne.test@evil.test/",
        "https://video.nocturne.test.evil.test/",
        "javascript:alert(1)",
        "//video.nocturne.test/x",
    ] {
        assert_eq!(embed(bad, &c), Embed::Link, "{bad}");
    }
    assert_eq!(embed_host("https://"), None);
    // A disallowed embed is a link; a dangerous scheme is not even a link.
    assert!(one(json!({"kind": "embed", "url": "https://evil.test/v"}))
        .contains("href=\"https://evil.test/v\""));
    let js = one(json!({"kind": "embed", "url": "javascript:alert(1)"}));
    assert!(!js.contains("href"), "{js}");
}

#[test]
fn columns_nest_to_a_cap() {
    let mut v = json!({"kind": "heading", "level": 1, "text": "deep"});
    for _ in 0..MAX_DEPTH {
        v = json!({"kind": "columns", "columns": [[v]]});
    }
    let html = one(v.clone());
    assert!(
        html.contains("<h1>deep</h1>") && !html.contains(PLACEHOLDER),
        "{html}"
    );
    assert_eq!(html.matches("li-columns").count(), MAX_DEPTH);
    let deeper = json!({"kind": "columns", "columns": [[v]]});
    let html = one(deeper);
    assert!(
        html.contains(PLACEHOLDER) && !html.contains("deep"),
        "{html}"
    );
}

#[test]
fn network_paths_never_render() {
    for u in [
        "/\\evil.test/x",
        "\u{0}\\\\evil.test",
        " //evil.test",
        "\t/\n/evil.test",
    ] {
        let img = one(json!({"kind": "image", "src": u, "alt": "a"}));
        let cta = one(json!({"kind": "cta", "label": "l", "href": u}));
        assert!(
            !img.contains("<img") && !cta.contains("href"),
            "{u:?}: {img} {cta}"
        );
    }
}
