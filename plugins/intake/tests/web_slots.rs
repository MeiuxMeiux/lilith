//! W5-07b free slots: GET /slots honors the live hours, blocked dates, lead time and
//! the per-day cap, shows no PII, and refuses bad ranges.

use crate::web_rig;

use serde_json::json;
use web_rig::{local, web, SETTINGS};

async fn slots(w: &web_rig::Web) -> Vec<i64> {
    let (from, to) = (local(2026, 11, 23, 0, 0), local(2026, 11, 29, 0, 0));
    let (code, v) = w
        .call(
            "GET",
            &format!("/slots?from={from}&to={to}"),
            None,
            false,
            None,
        )
        .await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["tz"], json!("America/New_York"));
    let list = v["slots"].as_array().unwrap();
    assert!(
        list.iter().all(|s| s.as_object().unwrap().len() == 2),
        "no PII"
    );
    list.iter()
        .map(|s| s["start_ms"].as_i64().unwrap())
        .collect()
}

#[tokio::test]
async fn slots_follow_hours_blocked_dates_lead_and_bookings() {
    let w = web();
    let all = slots(&w).await;
    assert_eq!(
        all.len(),
        32,
        "Mon, Tue, Wed, Fri x 8; Thanksgiving and the weekend off"
    );
    assert_eq!(all[0], local(2026, 11, 23, 9, 0));
    assert!(!all.contains(&local(2026, 11, 26, 10, 0)), "blocked date");
    assert!(!all.contains(&local(2026, 11, 23, 16, 30)));
    assert_eq!(*all.last().unwrap(), local(2026, 11, 27, 16, 0));

    // Lead time of 54h from Sat 10:00Z = Mon 16:00Z = 11:00 New York.
    w.lib
        .save(&SETTINGS.replace("\"lead_hours\":24", "\"lead_hours\":54"));
    let led = slots(&w).await;
    assert_eq!(led[0], local(2026, 11, 23, 11, 0));
    assert_eq!(led.len(), 30);

    w.lib
        .save(&SETTINGS.replace("\"mon_open\":\"09:00\"", "\"mon_open\":\"15:00\""));
    assert_eq!(
        slots(&w).await[0],
        local(2026, 11, 23, 15, 0),
        "hours read live"
    );

    w.lib.save(SETTINGS);
    for h in [9, 11] {
        let id = w.lib.quoted(7 * web_rig::DAY);
        w.lib.intake.book(id, local(2026, 11, 24, h, 0)).unwrap();
    }
    let after = slots(&w).await;
    assert_eq!(after.len(), 24, "Tuesday is full at two a day");
    assert!(!after
        .iter()
        .any(|s| (local(2026, 11, 24, 0, 0)..local(2026, 11, 25, 0, 0)).contains(s)));

    for bad in [
        "/slots",
        "/slots?from=5&to=1",
        "/slots?from=0&to=999999999999",
        "/slots?from=a&to=1",
    ] {
        assert_eq!(w.call("GET", bad, None, false, None).await.0, 400, "{bad}");
    }
}
