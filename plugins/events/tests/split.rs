//! Upcoming vs past, decided in each event's own time zone; cancelled events stay
//! listed (marked for strike-through); `past` status always lands in past.

use crate::common;

use common::{gig, rig, send, HOUR, NOW};
use lilith_plugin_events::{public, Status};
use serde_json::Value;

fn ids(v: &Value, key: &str) -> Vec<String> {
    v[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["title"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn the_split_follows_the_event_time_zone() {
    let r = rig("events_tz");
    // 03:00Z on the same UTC day as NOW (12:00Z): still today in UTC, but 19:00 the
    // previous evening in Los Angeles, whose day ended at 08:00Z.
    let at = NOW - 9 * HOUR;
    r.svc.create("ed", &gig("Nocturne UTC", at, "UTC")).unwrap();
    r.svc
        .create("ed", &gig("Nocturne LA", at, "America/Los_Angeles"))
        .unwrap();
    let mut ended = gig("Nocturne Ended", NOW - 2 * HOUR, "UTC");
    ended.ends_at = Some(NOW - HOUR);
    r.svc.create("ed", &ended).unwrap();
    let mut marked = gig("Nocturne Marked", NOW + 48 * HOUR, "UTC");
    marked.status = Status::Past;
    r.svc.create("ed", &marked).unwrap();
    let (_, body) = send(&r.svc, "GET", "/list.json", None, None).await;
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(ids(&v, "upcoming"), ["Nocturne UTC"]);
    let past = ids(&v, "past");
    assert_eq!(past.len(), 3, "{past:?}");
    for t in ["Nocturne LA", "Nocturne Ended", "Nocturne Marked"] {
        assert!(past.contains(&t.to_string()), "{t}");
    }
    let la = v["past"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["title"] == "Nocturne LA")
        .unwrap();
    assert_eq!(
        (la["date"].as_str(), la["time"].as_str()),
        (Some("2027-01-14"), Some("19:00"))
    );
}

#[tokio::test]
async fn cancelled_events_stay_listed_and_marked() {
    let r = rig("events_cancel");
    let mut c = gig("Nocturne Off", NOW + 24 * HOUR, "Europe/Berlin");
    c.status = Status::Cancelled;
    let id = r.svc.create("ed", &c).unwrap();
    let all = r.svc.public().unwrap();
    let (up, past) = public::split(all, NOW);
    assert!(past.is_empty());
    assert_eq!(up.len(), 1);
    assert!(up[0].cancelled);
    let (_, body) = send(&r.svc, "GET", "/list.json", None, None).await;
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["upcoming"][0]["cancelled"], true);
    assert_eq!(
        v["jsonld"][0]["eventStatus"],
        "https://schema.org/EventCancelled"
    );
    assert_eq!(v["jsonld"][0]["@type"], "MusicEvent");
    let (_, ics) = send(&r.svc, "GET", &format!("/{id}.ics"), None, None).await;
    assert!(ics.contains("STATUS:CANCELLED\r\n"));
}
