//! `subscribe`: links to the guarded signup page (never an inline form, which would post
//! without the host's time token and nonce); consent note from the block or the default;
//! escaped text; bad slugs and long texts become the placeholder.
use lilith_plugin_content::blocks::subscribe::{html, markdown, words, Subscribe};
use lilith_plugin_content::blocks::PLACEHOLDER;
use lilith_skin::render::subscribe::{CONSENT_DEFAULT, SUBSCRIBE_PAGE};
use serde_json::json;

fn block(v: serde_json::Value) -> Subscribe {
    serde_json::from_value(v).unwrap()
}

#[test]
fn links_to_the_guarded_page_for_its_list() {
    let h = html(&block(json!({"list": "updates", "title": "Follow along"})));
    assert!(h.contains(&format!("href=\"{SUBSCRIBE_PAGE}?list=updates\"")));
    assert_eq!(SUBSCRIBE_PAGE, "/p/mail/lists/subscribe");
    assert!(h.contains("<h2>Follow along</h2>"));
    assert!(h.contains(">Subscribe</a>"));
}

#[test]
fn never_an_inline_form_or_native_field() {
    let h = html(&block(json!({"list": "updates"})));
    for bad in ["<form", "<input", "<button", "<select", "style=", "<script"] {
        assert!(!h.contains(bad), "{bad} in {h}");
    }
    assert!(h.contains("class=\"li-contact li-subscribe\""));
    assert!(h.contains("class=\"li-contact-send li-subscribe-go\""));
}

#[test]
fn consent_text_from_the_block_else_default() {
    let own = block(json!({"list": "news", "consent": "One link, then monthly notes."}));
    assert!(html(&own).contains("One link, then monthly notes."));
    let blank = block(json!({"list": "news", "consent": "  "}));
    assert!(html(&blank).contains(CONSENT_DEFAULT));
    assert!(html(&block(json!({"list": "news"}))).contains(CONSENT_DEFAULT));
}

#[test]
fn text_is_escaped() {
    let b = block(json!({"list": "news", "title": "<b>x</b>", "button": "Go & \"join\""}));
    let h = html(&b);
    assert!(h.contains("&lt;b&gt;x&lt;/b&gt;"));
    assert!(!h.contains("<b>x"));
    assert!(!h.contains("Go & \"join\""));
}

#[test]
fn bad_shapes_are_the_placeholder() {
    let long = "x".repeat(81);
    for v in [
        json!({"list": ""}),
        json!({"list": "News"}),
        json!({"list": "a b"}),
        json!({"list": "x\"><script>"}),
        json!({"list": "a".repeat(65)}),
        json!({"list": "news", "button": long}),
        json!({"list": "news", "intro": "y".repeat(601)}),
    ] {
        let b = block(v);
        assert_eq!(html(&b), PLACEHOLDER);
        assert_eq!(markdown(&b), PLACEHOLDER);
    }
}

#[test]
fn words_and_markdown() {
    let b =
        block(json!({"list": "news", "title": "Notes", "intro": "Now and then", "button": "Join"}));
    assert_eq!(words(&b), ["Notes", "Now and then", "Join"]);
    assert_eq!(
        markdown(&b),
        format!("## Notes\n\n[Join]({SUBSCRIBE_PAGE}?list=news)")
    );
}
