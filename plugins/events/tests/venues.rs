//! Edit venues (BURN-DJCHAN-A2-06 in the product plan): POST /admin/venues/{id} behind
//! events.manage, checked like a new venue, audited, and every event at the venue follows.

use crate::common;

use common::{gig, rig, send, NOW};
use lilith_plugin_events::venue::Venue;

fn hall() -> Venue {
    Venue {
        id: String::new(),
        name: "Nocturne Hall".into(),
        city: "Nocturne City".into(),
        address: String::new(),
        url: String::new(),
    }
}

#[tokio::test]
async fn edit_venue_needs_manage_and_refuses_bad_input() {
    let r = rig("events_venue_edit_auth");
    let vid = r.svc.add_venue("boss", &hall()).unwrap();
    let path = format!("/admin/venues/{vid}");
    let ok = r#"{"name":"Nocturne Hall","city":"Nocturne City","address":"1 Dock St","url":"https://hall.example"}"#;
    let post = |who: Option<&'static str>, p: String, b: &str| {
        let b = b.to_string();
        let svc = r.svc.clone();
        async move { send(&svc, "POST", &p, who, Some(b)).await.0 }
    };
    assert_eq!(post(None, path.clone(), ok).await, 401);
    assert_eq!(
        post(Some("ed"), path.clone(), ok).await,
        403,
        "editor lacks events.manage"
    );
    assert_eq!(
        post(Some("boss"), "/admin/venues/nope".into(), ok).await,
        404
    );
    let http = r#"{"name":"Nocturne Hall","url":"http://hall.example"}"#;
    assert_eq!(post(Some("boss"), path.clone(), http).await, 400);
    assert_eq!(
        post(Some("boss"), path.clone(), r#"{"name":"  "}"#).await,
        400
    );
    let acts = r.actions.lock().unwrap().clone();
    assert_eq!(acts, ["events.venue.create"], "refusals write no audit row");
    assert_eq!(post(Some("boss"), path, ok).await, 200);
    let acts = r.actions.lock().unwrap().clone();
    assert_eq!(acts, ["events.venue.create", "events.venue.update"]);
}

#[tokio::test]
async fn every_event_at_the_venue_follows_the_edit() {
    let r = rig("events_venue_edit_follow");
    let vid = r.svc.add_venue("boss", &hall()).unwrap();
    for t in ["Nocturne One", "Nocturne Two"] {
        let mut g = gig(t, NOW + 48 * common::HOUR, "UTC");
        g.venue_id = Some(vid.clone());
        r.svc.create("ed", &g).unwrap();
    }
    let v = Venue {
        address: "1 Dock St".into(),
        name: "Nocturne Hall East".into(),
        ..hall()
    };
    assert!(r.svc.update_venue("boss", &vid, &v).unwrap());
    assert!(!r.svc.update_venue("boss", "nope", &v).unwrap());
    let all = r.svc.venues().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(
        (all[0].name.as_str(), all[0].address.as_str()),
        ("Nocturne Hall East", "1 Dock St")
    );
    let (_, list) = send(&r.svc, "GET", "/list.json", None, None).await;
    assert!(list.matches("Nocturne Hall East").count() >= 2, "{list}");
}
