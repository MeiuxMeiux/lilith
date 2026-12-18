//! DS-97: the booking link takes an https URL or a site path (`/book`), so the seeded
//! value saves in the settings form; `//host`, `http:`, `javascript:` and backslashes
//! are refused by the schema pattern and dropped by the renderer.

use lilith_plugin_content::site::{chrome, Settings};
use serde_json::{json, Value};

const BAD: &[&str] = &[
    "//evil.test/x",
    "http://book.test",
    "javascript:alert(1)",
    "/\\evil.test",
    "\\\\evil.test",
    "/%2Fevil.test",
    "book",
];

fn booking(url: &str) -> Option<String> {
    let s = Settings::from_value(json!({"contact": {"booking_url": url, "booking_label": "Book"}}));
    let c = chrome(&s, "https://nocturne.test", "N");
    c.contact
        .into_iter()
        .find(|(t, _)| t == "Book")
        .map(|(_, h)| h)
}

#[test]
fn site_path_and_https_render_bad_values_do_not() {
    assert_eq!(booking("/book").as_deref(), Some("/book"));
    assert_eq!(
        booking("https://book.test/n").as_deref(),
        Some("https://book.test/n")
    );
    for b in BAD {
        assert_eq!(booking(b), None, "{b}");
    }
    // Readers trim; the panel's pattern refuses the padded form before it is saved.
    assert_eq!(booking(" /book ").as_deref(), Some("/book"));
}

#[test]
fn schema_lets_the_seed_save() {
    let s: Value = serde_json::from_str(include_str!("../settings.schema.json")).unwrap();
    let f = &s["properties"]["contact"]["properties"]["booking_url"];
    // format "uri" makes the panel demand an absolute URL; the pattern carries the rule.
    assert!(f.get("format").is_none(), "{f}");
    let want = r"^(https://[^\s\\]+|/([^/\\\s][^\\\s]*)?)$";
    assert_eq!(f["pattern"], want);
}
