//! The event schema: enums of short tokens or bounded ints only; no free text.

use lilith_plugin_telemetry::schema::{Prop, Schema, BUILTIN};

#[test]
fn builtin_schema_parses_and_declares_no_free_text() {
    let s = Schema::parse(BUILTIN).unwrap();
    assert!(!s.events.is_empty());
    for ev in s.events.values() {
        for p in ev.props.values() {
            assert!(matches!(p, Prop::Enum { .. } | Prop::Int { .. }));
        }
    }
}

#[test]
fn free_text_or_unbounded_props_are_refused() {
    let bad = [
        r#"{"version":1,"events":{"a.b":{"props":{"note":{"type":"string"}}}}}"#,
        r#"{"version":1,"events":{"a.b":{"props":{"n":{"min":0}}}}}"#,
        r#"{"version":1,"events":{"a.b":{"props":{"n":{"min":5,"max":1}}}}}"#,
        r#"{"version":1,"events":{"a.b":{"props":{"n":{"min":0,"max":9000000}}}}}"#,
        r#"{"version":1,"events":{"a.b":{"props":{"n":{"enum":[]}}}}}"#,
        r#"{"version":1,"events":{"a.b":{"props":{"n":{"enum":["Has Space"]}}}}}"#,
        r#"{"version":1,"events":{"a.b":{"props":{"n":{"enum":["x"],"min":0,"max":1}}}}}"#,
        r#"{"version":1,"events":{"Nocturne Event":{}}}"#,
        r#"{"version":1,"events":{},"extra":true}"#,
    ];
    for json in bad {
        assert!(Schema::parse(json).is_err(), "accepted: {json}");
    }
}
