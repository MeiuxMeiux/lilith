//! ics-out: the feed validates (RFC 5545), cancels instead of deleting, and a rotated
//! token kills the old URL (also over HTTP).

use crate::common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::{rig, validate, DAY, HOUR, NOW};
use lilith_plugin_calendar::{router, CalendarProvider, Entry, IcsOut, Span};
use tower::ServiceExt;

fn entry(uid: &str, start: i64, summary: &str) -> Entry {
    Entry {
        uid: uid.into(),
        span: Span::new(start, start + 5 * HOUR).unwrap(),
        summary: summary.into(),
        place: "The Nocturne Room, 1 Main St".into(),
        contact: "Ada, ada@nocturne.example".into(),
    }
}

#[test]
fn feed_validates_and_escapes() {
    let r = rig();
    let out = IcsOut(r.cal.clone());
    let long = "Nocturne residency; night one, with a very long title that must fold ✨ over several lines";
    out.upsert(&entry("req-1", NOW + DAY, long)).unwrap();
    out.upsert(&entry(
        "req-2",
        NOW + 2 * DAY,
        "Line\nbreak, comma; semi \\ slash",
    ))
    .unwrap();
    let ics = r.cal.render().unwrap();
    assert_eq!(validate(&ics), 2);
    assert!(ics.contains("UID:req-1@nocturne.example"));
    assert!(ics.contains(r"SUMMARY:Line\nbreak\, comma\; semi \\ slash"));
    assert!(ics.contains("DTSTART:20261122T100000Z"));
    assert!(ics.contains("STATUS:CONFIRMED"));
}

#[test]
fn remove_cancels_with_a_higher_sequence() {
    let r = rig();
    let out = IcsOut(r.cal.clone());
    let id = out.upsert(&entry("req-1", NOW + DAY, "Gig")).unwrap();
    out.remove(&id).unwrap();
    out.remove("unknown").unwrap();
    let ics = r.cal.render().unwrap();
    assert_eq!(validate(&ics), 1);
    assert!(ics.contains("STATUS:CANCELLED") && ics.contains("SEQUENCE:1"));
}

#[test]
fn old_entries_leave_the_feed() {
    let r = rig();
    r.cal
        .upsert_entry(&entry("old", NOW - 40 * DAY, "Old"))
        .unwrap();
    r.cal.upsert_entry(&entry("new", NOW + DAY, "New")).unwrap();
    let ics = r.cal.render().unwrap();
    assert_eq!(validate(&ics), 1);
    assert!(!ics.contains("UID:old@"));
}

#[test]
fn rotate_kills_the_old_token() {
    let r = rig();
    assert!(r.cal.feed("0".repeat(32).as_str()).unwrap().is_none());
    let a = r.cal.rotate_token().unwrap();
    assert!(r.cal.feed(&a).unwrap().is_some());
    let b = r.cal.rotate_token().unwrap();
    assert_ne!(a, b);
    assert!(r.cal.feed(&a).unwrap().is_none(), "old URL must die");
    assert!(r.cal.feed(&b).unwrap().is_some());
    let stored: Vec<(String,)> = r
        .store
        .read(|t| t.all("SELECT hash FROM calendar_feed_tokens", []))
        .unwrap();
    assert!(
        stored.iter().all(|(h,)| h != &a && h != &b),
        "only hashes are stored"
    );
}

#[tokio::test]
async fn feed_route_serves_live_tokens_only() {
    let r = rig();
    r.cal
        .upsert_entry(&entry("req-1", NOW + DAY, "Gig"))
        .unwrap();
    let old = r.cal.rotate_token().unwrap();
    let live = r.cal.rotate_token().unwrap();
    let app = router(r.cal.clone());
    let get = |p: String| Request::get(p).body(Body::empty()).unwrap();
    let ok = app
        .clone()
        .oneshot(get(format!("/feed/{live}.ics")))
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    let ct = ok.headers()["content-type"].to_str().unwrap();
    assert!(ct.starts_with("text/calendar"));
    assert_eq!(ok.headers()["cache-control"], "private, no-store");
    for p in [
        format!("/feed/{old}.ics"),
        format!("/feed/{live}"),
        "/feed/x.ics".into(),
    ] {
        let res = app.clone().oneshot(get(p)).await.unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    }
}
