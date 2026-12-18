//! The trait is object safe and the fixture provider behaves like a calendar.

use lilith_plugin_calendar::{CalendarProvider, Entry, FixtureProvider, Health, Span};

#[test]
fn fixture_provider_round_trips() {
    let a = Span::new(10, 20).unwrap();
    let b = Span::new(30, 40).unwrap();
    let p: Box<dyn CalendarProvider> = Box::new(FixtureProvider::with_busy(&[b, a]));
    assert_eq!(p.busy(Span::new(0, 25).unwrap()).unwrap(), vec![a]);
    assert_eq!(p.busy(Span::new(0, 100).unwrap()).unwrap(), vec![a, b]);
    let e = Entry {
        uid: "r1".into(),
        span: a,
        summary: "Gig".into(),
        place: String::new(),
        contact: String::new(),
    };
    let id = p.upsert(&e).unwrap();
    p.remove(&id).unwrap();
    p.remove("unknown").unwrap();
    assert!(matches!(p.health(), Health::Ok { .. }));
    assert!(Span::new(5, 5).is_err());
}
