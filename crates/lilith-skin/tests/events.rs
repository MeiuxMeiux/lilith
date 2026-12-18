//! DS-10 event lists: cancelled stays listed and struck, `next` shows one card, an
//! empty list says so, text is escaped, the JSON-LD data block cannot close its script,
//! and unsafe ticket links or off-site ICS paths never render.
use lilith_skin::render::{Block, EventCard, EventList, EventMode};

fn card(title: &str, cancelled: bool) -> EventCard {
    EventCard {
        title: title.into(),
        date: "2026-12-31".into(),
        time: "23:00".into(),
        at: "2026-12-31T22:00:00Z".into(),
        place: "Nocturne Hall, Berlin".into(),
        ticket_url: Some("https://tickets.example/nye".into()),
        ics: "/p/events/01ABC.ics".into(),
        cancelled,
        jsonld: None,
    }
}

fn list(mode: EventMode, items: Vec<EventCard>) -> String {
    Block::Events(EventList {
        title: Some("Dates".into()),
        mode,
        items,
        ..EventList::default()
    })
    .html()
}

#[test]
fn cancelled_is_listed_struck_without_tickets() {
    let h = list(
        EventMode::Upcoming,
        vec![card("NYE", true), card("Live", false)],
    );
    assert!(
        h.contains("<s>NYE</s>") && h.contains("li-event--cancelled"),
        "{h}"
    );
    assert_eq!(h.matches("li-event-tix").count(), 1, "{h}");
    assert!(h.contains("datetime=\"2026-12-31T22:00:00Z\"") && h.contains("2026-12-31 23:00"));
    assert!(h.contains("href=\"/p/events/01ABC.ics\""), "{h}");
}

#[test]
fn next_shows_one_and_empty_lists_say_so() {
    let h = list(EventMode::Next, vec![card("A", false), card("B", false)]);
    assert!(
        h.contains("data-mode=\"next\"") && h.contains("A") && !h.contains(">B<"),
        "{h}"
    );
    assert!(list(EventMode::Upcoming, vec![]).contains("No dates announced yet."));
    assert!(list(EventMode::Past, vec![]).contains("No past dates yet."));
}

#[test]
fn hostile_text_links_and_jsonld_are_contained() {
    let mut c = card("<img src=x onerror=1>", false);
    c.ticket_url = Some("javascript:alert(1)".into());
    c.jsonld = Some(r#"{"name":"</script><script>alert(1)</script>"}"#.into());
    let h = list(EventMode::Upcoming, vec![c]);
    assert!(!h.contains("<img") && !h.contains("javascript:"), "{h}");
    assert_eq!(h.matches("</script>").count(), 1, "{h}");
    let mut off = card("Off", false);
    off.ics = "https://evil.example/x.ics".into();
    assert!(!list(EventMode::Upcoming, vec![off]).contains("evil.example"));
}

#[test]
fn round_trips_as_a_tagged_block() {
    let b = Block::Events(EventList {
        event_kind: Some("radio".into()),
        ..EventList::default()
    });
    let v = serde_json::to_value(&b).unwrap();
    assert_eq!(v["kind"], "events");
    assert_eq!(serde_json::from_value::<Block>(v).unwrap(), b);
}
