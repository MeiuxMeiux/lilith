//! The settings `booking` object as the panel and `site/settings` save it.

mod common;

use common::rig;
use lilith_plugin_intake::engine::rules::Rules;

/// The form the settings panel and `site/settings` can save: rules beside `preset`.
#[test]
fn flat_booking_settings_set_the_rules_and_the_schema_lists_every_preset() {
    let r = rig();
    r.save(r#"{"booking":{"preset":"request-confirm","hold_minutes":4320,"lead_hours":72}}"#);
    let p = r.intake.setup().unwrap();
    assert_eq!(p.preset, "request-confirm");
    assert_eq!(
        (p.rules.hold_minutes, p.rules.lead_hours),
        (Some(4320), Some(72))
    );
    r.save(r#"{"booking":{}}"#);
    assert_eq!(r.intake.setup().unwrap().preset, "request-confirm");

    let s: serde_json::Value =
        serde_json::from_str(include_str!("../settings.schema.json")).unwrap();
    let props = s["properties"]["booking"]["properties"]
        .as_object()
        .unwrap();
    let mut listed: Vec<String> = serde_json::from_value(props["preset"]["enum"].clone()).unwrap();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/presets");
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| {
            f.unwrap()
                .path()
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into()
        })
        .collect();
    listed.sort();
    files.sort();
    assert_eq!(listed, files, "a new preset joins the settings list");
    for k in props.keys().filter(|k| *k != "preset") {
        assert!(Rules::KEYS.contains(&k.as_str()), "{k} is a booking rule");
    }
}
