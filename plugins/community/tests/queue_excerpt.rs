//! Queue excerpts: plain text from the block model (marks and links dropped, HTML-like
//! input kept as literal text), whitespace folded, 200-char cap on a char boundary with
//! an ellipsis, "" for hidden/deleted/malformed; the queue order is unchanged.

mod common;

use common::moderation::{modrig, MO};
use common::{new, say, text, ADA, BO};
use lilith_plugin_community::moderation::{excerpt, EXCERPT_CHARS};
use serde_json::json;

#[test]
fn excerpt_is_plain_text_from_the_spans() {
    let r = modrig("qx_plain");
    r.c.set_comments("docs", true).unwrap();
    let body = json!([
        { "text": "Night  at\n\n" },
        { "text": "Nocturne", "marks": ["bold"] },
        { "text": " see ", "marks": ["italic"] },
        { "text": "docs", "marks": [{ "link": { "href": "https://example.com/d" } }] },
        { "text": "\t<img src=x onerror=alert(1)><b>x</b> " }
    ]);
    let id = r.c.post(&new("docs", None, ADA, body)).unwrap();
    r.c.flag(BO, &id, "spam", "").unwrap();
    let q = r.c.queue(MO).unwrap();
    assert_eq!(
        q[0].excerpt,
        "Night at Nocturne see docs <img src=x onerror=alert(1)><b>x</b>"
    );
    assert!(!q[0].excerpt.contains("href"), "no markup from marks");
}

#[test]
fn cap_respects_multibyte_chars() {
    let long = "夜".repeat(150) + &"é🌙".repeat(50);
    let body = json!([{ "text": long }]).to_string();
    let e = excerpt(&body, false);
    assert_eq!(e.chars().count(), EXCERPT_CHARS);
    assert!(e.ends_with('…'));
    assert!(e.starts_with(&"夜".repeat(150)));
    let exact = "🌙".repeat(EXCERPT_CHARS);
    let e = excerpt(&json!([{ "text": exact }]).to_string(), false);
    assert_eq!(e, exact, "exactly at the cap is not cut");
    let spaced = "a".repeat(198) + "   bcd";
    let e = excerpt(&json!([{ "text": spaced }]).to_string(), false);
    assert_eq!(
        e,
        "a".repeat(198) + "…",
        "no trailing space before the ellipsis"
    );
}

#[test]
fn gone_or_malformed_bodies_give_empty() {
    let body = json!([{ "text": "Nocturne" }]).to_string();
    assert_eq!(excerpt(&body, true), "");
    assert_eq!(excerpt("not json", false), "");
    assert_eq!(excerpt("{\"text\":1}", false), "");
    assert_eq!(excerpt(&json!([{ "text": " \n " }]).to_string(), false), "");
}

#[test]
fn queue_order_is_unchanged() {
    let r = modrig("qx_order");
    r.c.set_comments("docs", true).unwrap();
    let ids: Vec<String> = ["first", "second", "third"]
        .iter()
        .map(|t| say(&r.c, "docs", None, t))
        .collect();
    for id in ids.iter().rev() {
        r.c.flag(BO, id, "spam", "").unwrap();
    }
    r.c.post(&new("docs", None, BO, text("fourth"))).unwrap();
    let q = r.c.queue(MO).unwrap();
    let got: Vec<(&str, &str)> = q
        .iter()
        .map(|i| (i.comment.as_str(), i.excerpt.as_str()))
        .collect();
    let want: Vec<(&str, &str)> = ids
        .iter()
        .map(String::as_str)
        .zip(["first", "second", "third"])
        .collect();
    assert_eq!(got, want, "rowid order, excerpt per row");
}
