//! BK-10 S10 through lilithd (BK-13): a touring artist whose owner lives in New York
//! takes a date at a Los Angeles venue. The guest types 8 pm in the venue zone; the
//! row stores UTC ms + the venue zone, the venue reads 8 pm and a New York viewer 11 pm,
//! the calendar entry holds the same UTC span, and the .ics names TZID = the venue.
#![cfg(all(feature = "intake", feature = "calendar"))]

mod intake_kit;

use intake_kit::{form, guest, rules, save_rules, HOUR};
use lilith_plugin_intake::engine::invite::{ics, Invite, Method};
use lilith_plugin_intake::engine::zone::{local, show, to_utc, zone};
use lilithd::wire::now_ms;
use serde_json::json;

const LA: &str = "America/Los_Angeles";
const NY: &str = "America/New_York";

#[tokio::test]
async fn s10_touring_artist_venue_la_owner_ny() {
    let (r, owner) = intake_kit::rig();
    r.booted.state.plugins.enable("calendar").unwrap();
    let mut s = rules("00:00", "23:59", 60);
    s["tz"] = json!(NY);
    s["requests"] = json!({ "enabled": true, "lead_hours": 0, "horizon_months": 12,
        "hold_days": 5, "max_open_per_email": 3, "per_email_hour": 3, "per_day": 2,
        "buffer_minutes": 0, "max_hours": 12, "days": "mon,tue,wed,thu,fri,sat,sun",
        "blackouts": "", "zones": LA });
    save_rules(&r, &owner, &s).await;
    let (la, ny) = (zone(LA).unwrap(), zone(NY).unwrap());
    let date = local(now_ms() + 10 * 24 * HOUR, &la).unwrap().date();

    let url = format!("/p/intake/availability?from={date}&days=2");
    let (c, v) = guest(&r, "GET", &url, None).await;
    assert_eq!(c, 200, "{v}");
    assert_eq!(
        (v["tz"].clone(), v["zones"].clone()),
        (json!(NY), json!([NY, LA]))
    );

    let mut b = form(&r, "request").await;
    b["email"] = json!("ada@nocturne.example");
    b["name"] = json!("Nocturne Touring");
    b["venue"] = json!("Nocturne Hall");
    b["date"] = json!(date.to_string());
    b["start"] = json!("20:00");
    b["end"] = json!("23:00");
    b["zone"] = json!(LA);
    let (c, v) = guest(&r, "POST", "/p/intake/request", Some(&b)).await;
    assert_eq!(c, 202, "{v}");

    let rows = r.booted.state.store.read(|c| {
        c.one::<(String, i64, i64, String)>(
            "SELECT id, start_ms, end_ms, tz || ' ' || day FROM intake_requests",
            [],
        )
    });
    let (id, start, end, at) = rows.unwrap();
    let want = to_utc(date.at(20, 0, 0, 0), &la).unwrap();
    assert_eq!((start, end - start), (want, 3 * HOUR), "stored UTC");
    assert_eq!(at, format!("{LA} {date}"), "venue zone + day");
    let tz = at.split(' ').next().unwrap().to_string();

    let seen = show(start, &la, &ny).unwrap();
    assert!(seen.venue.contains("8:00 PM P"), "{seen:?}");
    let viewer = seen.viewer.expect("NY differs from LA");
    assert!(viewer.contains("11:00 PM E"), "{viewer}");
    assert_eq!(
        show(start, &la, &la).unwrap().viewer,
        None,
        "same zone: one time"
    );

    let url = format!("/p/intake/admin/requests/{id}/accept");
    let (c, _, t) = r.call("POST", &url, Some(&owner), true, Some("{}")).await;
    assert_eq!(c, 200, "{t}");
    let q = "SELECT start_ms, end_ms FROM calendar_entries WHERE uid = ?1";
    let uid = format!("intake-request-{id}");
    let span = r.booted.state.store.read(|c| c.one::<(i64, i64)>(q, [uid]));
    assert_eq!(span.unwrap(), (start, end), "calendar keeps the UTC span");

    let inv = Invite {
        method: Method::Request,
        uid: &id,
        host: "nocturne.example",
        sequence: 0,
        stamp_ms: now_ms(),
        start_ms: start,
        end_ms: end,
        tz: &tz,
        summary: "Nocturne Touring",
        location: "Nocturne Hall",
        organizer: "owner@nocturne.example",
        attendee: "ada@nocturne.example",
    };
    let s = ics(&inv).unwrap();
    let d = date.strftime("%Y%m%d");
    let has = |l: &str| s.split("\r\n").any(|x| x == l);
    assert!(has(&format!("DTSTART;TZID={LA}:{d}T200000")), "{s}");
    assert!(has(&format!("DTEND;TZID={LA}:{d}T230000")), "{s}");
    assert!(has(&format!("TZID:{LA}")), "{s}");
}
