//! DOGFOOD-04: a derived summary joins top-level blocks as sentences ("Nocturne. Welcome
//! to Nocturne."), never doubles a stop, and keeps the [`text::SUMMARY_CHARS`] cap.
use lilith_plugin_content::discover::text;
use serde_json::{json, Value};

fn heading(t: &str) -> Value {
    json!({"kind": "heading", "level": 2, "text": t})
}
fn para(t: &str) -> Value {
    json!({"kind": "rich_text", "spans": [{"text": t}]})
}

#[test]
fn heading_and_body_read_as_two_sentences() {
    let doc = [heading("Nocturne"), para("Welcome to Nocturne.")];
    assert_eq!(
        text::summary(&text::lower(&doc)),
        "Nocturne. Welcome to Nocturne."
    );
}

#[test]
fn an_existing_stop_is_not_doubled() {
    for end in ["Done!", "Ready?", "Plans:", "Simple plans."] {
        let doc = [heading(end), para("Next")];
        assert_eq!(text::lower(&doc), format!("{end} Next"), "{end}");
    }
    let empty = [heading(" "), para("Only")];
    assert_eq!(text::lower(&empty), "Only", "blank blocks add no stop");
}

#[test]
fn words_inside_one_block_stay_space_joined() {
    let list = json!({"kind": "list", "ordered": false, "items": ["Lanterns", "moths"]});
    assert_eq!(text::lower(&[list]), "Lanterns moths");
}

#[test]
fn the_summary_cap_is_unchanged() {
    let long = "word ".repeat(100);
    let doc = [heading("Nocturne"), para(&long)];
    let s = text::summary(&text::lower(&doc));
    assert!(s.starts_with("Nocturne. word word"), "{s}");
    assert!(s.ends_with('\u{2026}'));
    assert!(s.chars().count() <= text::SUMMARY_CHARS + 1, "{s}");
}
