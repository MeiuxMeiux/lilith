//! DS-10 `next_event` / `events_list`: the block stores a query only and lowers to an
//! item-less skin list (the host fills it); a bad kind or limit is the placeholder.
use lilith_plugin_content::blocks::events::Events;
use lilith_plugin_content::blocks::PLACEHOLDER;
use lilith_plugin_content::blocks::{lower_all, ContentBlock, RenderCfg, SkinBlock as S};
use lilith_skin::render::EventMode;
use serde_json::{json, Value};

fn lower(v: Value) -> S {
    lower_all(&[v], &RenderCfg::default()).remove(0)
}

#[test]
fn next_and_list_lower_to_empty_skin_lists() {
    let S::Events(n) = lower(json!({"kind": "next_event", "title": "Next", "show": "past"})) else {
        panic!("next_event did not lower to an event list");
    };
    assert_eq!(
        (n.mode, n.title.as_deref()),
        (EventMode::Next, Some("Next"))
    );
    assert!(n.items.is_empty());
    let v = json!({"kind": "events_list", "show": "past", "event_kind": "radio", "limit": 5});
    let S::Events(l) = lower(v) else {
        panic!("events_list did not lower")
    };
    assert_eq!(
        (l.mode, l.event_kind.as_deref(), l.limit),
        (EventMode::Past, Some("radio"), Some(5))
    );
    let S::Events(d) = lower(json!({"kind": "events_list"})) else {
        panic!("default")
    };
    assert_eq!(d.mode, EventMode::Upcoming);
}

#[test]
fn private_or_unknown_kinds_and_bad_limits_are_the_placeholder() {
    for v in [
        json!({"kind": "events_list", "event_kind": "private"}),
        json!({"kind": "events_list", "event_kind": "<b>"}),
        json!({"kind": "events_list", "limit": 0}),
        json!({"kind": "events_list", "limit": 200}),
    ] {
        assert_eq!(
            lower(v.clone()),
            S::Paragraph {
                text: PLACEHOLDER.into()
            },
            "{v}"
        );
    }
    assert!(ContentBlock::parse(&json!({"kind": "events_list", "show": "sometime"})).is_none());
}

#[test]
fn stored_shape_round_trips_and_exports_no_event_data() {
    let v = json!({"kind": "events_list", "title": "Radio *shows*", "event_kind": "radio"});
    let b = ContentBlock::parse(&v).expect("parses");
    assert_eq!(serde_json::to_value(&b).unwrap(), v);
    let e: Events = serde_json::from_value(v).unwrap();
    assert_eq!(e.words().collect::<Vec<_>>(), ["Radio *shows*"]);
    let md = e.markdown(false);
    assert!(
        md.starts_with("## Radio \\*shows\\*") && md.ends_with("_[upcoming dates (radio)]_"),
        "{md}"
    );
    let next: Events = serde_json::from_value(json!({})).unwrap();
    assert_eq!(next.markdown(true), "_[next date]_");
}
