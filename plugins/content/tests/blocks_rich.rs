//! U3-09c: content kinds lower to the skin's rich variants (marks, frames, wrappers)
//! and every URL field goes through the skin's allowlist.

use lilith_plugin_content::blocks::embed_id;
use lilith_plugin_content::{render, RenderCfg};
use serde_json::{json, Value};

fn one(v: Value) -> String {
    let cfg = RenderCfg {
        embed_hosts: vec!["video.nocturne.test".into()],
        ..Default::default()
    };
    render(&[v], &cfg)
}

#[test]
fn embed_ids_are_typed() {
    for (u, id) in [
        ("https://video.nocturne.test/v/abc_D-9", Some("abc_D-9")),
        ("https://video.nocturne.test/v/42/?t=1#x", Some("42")),
        ("https://video.nocturne.test/", None),
        ("https://video.nocturne.test", None),
        ("https://video.nocturne.test/v/a.b", None),
        ("https://video.nocturne.test/v/%2F%2Fevil", None),
    ] {
        assert_eq!(embed_id(u).as_deref(), id, "{u}");
    }
}

#[test]
fn allowed_embed_is_a_frame_never_the_raw_url() {
    let h = one(
        json!({"kind": "embed", "url": "https://VIDEO.nocturne.test/watch/7?x=\"><b>", "title": "T"}),
    );
    assert!(
        h.starts_with("<iframe class=\"li-embed\" src=\"https://video.nocturne.test/embed/7\""),
        "{h}"
    );
    assert!(!h.contains("watch") && !h.contains("<b>"), "{h}");
    // Allowed host but no typed id: a plain link, as for any other host.
    let h = one(json!({"kind": "embed", "url": "https://video.nocturne.test/v/a.b"}));
    assert!(
        h.starts_with("<a class=\"li-cta\"") && !h.contains("iframe"),
        "{h}"
    );
}

#[test]
fn every_mark_renders_in_fixed_order() {
    let marks = json!(["code", "strike", "underline", "italic", "bold", {"link": {"href": "/n"}}]);
    let h = one(json!({"kind": "rich_text", "spans": [{"text": "<n>", "marks": marks}]}));
    assert_eq!(
        h,
        "<p><a href=\"/n\" rel=\"nofollow ugc\"><strong><em><u><s><code>&lt;n&gt;</code></s></u></em></strong></a></p>"
    );
}

#[test]
fn hostile_urls_in_every_url_field_never_render() {
    for u in [
        "/\\evil.test",
        "\u{0}//evil.test",
        "%2F%2Fevil.test",
        " javascript:x",
        "https://a@evil.test",
    ] {
        let docs = [
            json!({"kind": "rich_text", "spans": [{"text": "t", "marks": [{"link": {"href": u}}]}]}),
            json!({"kind": "gallery", "images": [{"src": u}]}),
            json!({"kind": "hero", "title": "t", "cta": {"label": "l", "href": u}}),
            json!({"kind": "columns", "columns": [[{"kind": "image", "src": u}, {"kind": "cta", "label": "l", "href": u}]]}),
        ];
        for d in docs {
            let h = one(d);
            assert!(!h.contains("href=") && !h.contains("src="), "{u:?}: {h}");
        }
    }
}

#[test]
fn gallery_and_columns_keep_their_wrappers() {
    let g = one(json!({"kind": "gallery", "images": []}));
    assert_eq!(g, "<div class=\"li-gallery\"></div>");
    let c = one(json!({"kind": "columns", "columns": [[{"kind": "nope"}], []]}));
    assert_eq!(
        c,
        "<div class=\"li-columns\"><div class=\"li-col\"><p>[This block cannot be shown]</p></div><div class=\"li-col\"></div></div>"
    );
}
