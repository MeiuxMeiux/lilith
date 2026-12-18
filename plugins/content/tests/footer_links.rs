//! OH-29: `nav.footer` (page slugs, comma separated) links published root pages in the
//! footer, in that order, whether or not the header nav hides them; a slug that is not
//! a published menu page (a draft, a typo) links nothing.

use lilith_plugin_content::site::Settings;
use serde_json::{json, Value};

fn menu() -> Vec<(String, String)> {
    [
        ("about", "About"),
        ("privacy", "Privacy"),
        ("accessibility", "Accessibility"),
    ]
    .iter()
    .map(|(s, t)| (s.to_string(), t.to_string()))
    .collect()
}

#[test]
fn footer_lists_published_pages_in_order() {
    let s = Settings::from_value(json!({"nav": {
        "hidden": "privacy, accessibility", "footer": " /accessibility/, privacy, draft-page,",
    }}));
    let want = vec![
        ("Accessibility".to_string(), "/accessibility".to_string()),
        ("Privacy".to_string(), "/privacy".to_string()),
    ];
    assert_eq!(s.footer(menu()), want);
    let nav: Vec<String> = s.nav(menu()).into_iter().map(|(s, _)| s).collect();
    assert_eq!(nav, ["about"], "header nav still hides them");
    assert!(Settings::from_value(json!({})).footer(menu()).is_empty());
}

#[test]
fn schema_takes_nav_footer() {
    let s: Value = serde_json::from_str(include_str!("../settings.schema.json")).unwrap();
    let f = &s["properties"]["nav"]["properties"]["footer"];
    assert_eq!(f["type"], "string");
    assert!(f["maxLength"].as_u64().is_some());
}
