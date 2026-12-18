//! The profile timeline (DD-36): other modules append booking, payment, check, message,
//! check-in/out and incident events; notes append their own; insert-only and logged.

mod common;

use common::rig;
use common::web::call;
use lilith_plugin_household::kids::NewKid;
use lilith_plugin_household::{Error, Subject};
use serde_json::json;

const EVENTS: [&str; 7] = [
    "booking", "payment", "check", "message", "checkin", "checkout", "incident",
];

#[tokio::test]
async fn the_timeline_takes_every_module_event() {
    let r = rig();
    let app = r.app();
    let k = NewKid {
        display_name: "Wren Nocturne".into(),
        birth_year: 2016,
        has_allergy: false,
        dietary: vec![],
    };
    let id = r.h.add_kid("ada", &k).unwrap();
    let s = Subject::kid(&id);
    for (i, ev) in EVENTS.iter().enumerate() {
        r.set(common::NOW + i as i64 * 1000);
        r.h.record(&s, ev, &format!("{ev} on the Nocturne run"), "desk")
            .unwrap();
    }
    r.h.record(
        &Subject::guardian("ada"),
        "payment",
        "Paid the Nocturne run",
        "desk",
    )
    .unwrap();
    let b = json!({"body": "Nocturne staff note"}).to_string();
    r.set(common::NOW + 10_000);
    let p = format!("/api/admin/profiles/kid/{id}");
    assert_eq!(
        call(&app, "POST", &format!("{p}/notes"), "staff", b.as_bytes())
            .await
            .0,
        200
    );

    let (s2, v) = call(&app, "GET", &p, "staff", b"").await;
    assert_eq!(s2, 200, "{v}");
    let types: Vec<&str> = v["timeline"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["type"].as_str().unwrap())
        .collect();
    assert_eq!(types[0], "note", "newest first");
    for ev in EVENTS {
        assert!(types.contains(&ev), "{ev} missing");
    }
    assert_eq!(
        types.len(),
        8,
        "the guardian's payment stays on the guardian"
    );
    assert_eq!(v["timeline"][1]["by"], "desk Nocturne");
    assert!(r
        .log()
        .iter()
        .any(|e| e.0 == "desk" && e.1 == id && e.2 == "timeline.checkin"));
}

#[test]
fn bad_events_are_refused_and_rows_never_change() {
    let r = rig();
    let k = NewKid {
        display_name: "Wren Nocturne".into(),
        birth_year: 2016,
        has_allergy: false,
        dietary: vec![],
    };
    let id = r.h.add_kid("ada", &k).unwrap();
    let s = Subject::kid(&id);
    assert!(matches!(
        r.h.record(&s, "refund-everything", "x", "desk"),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        r.h.record(&s, "incident", " ", "desk"),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        r.h.record(&Subject::kid("nobody"), "incident", "x", "desk"),
        Err(Error::Unknown)
    ));
    assert!(matches!(
        r.h.record(&Subject::guardian("stranger"), "booking", "x", "desk"),
        Err(Error::Unknown)
    ));
    assert!(matches!(
        Subject::parse("kid", "../etc"),
        Err(Error::Unknown)
    ));
    r.h.record(&s, "incident", "Scraped knee at the Nocturne stop", "desk")
        .unwrap();
    for sql in [
        "UPDATE household_timeline SET text = 'x' WHERE id > 0",
        "DELETE FROM household_timeline WHERE id > 0",
    ] {
        assert!(r.store.write(|c| c.execute(sql, [])).is_err(), "{sql}");
    }
    assert_eq!(r.h.timeline(&s, 50).unwrap().len(), 1);
}
