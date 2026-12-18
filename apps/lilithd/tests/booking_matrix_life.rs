//! BK-10 S8 through lilithd (BK-11): the intake tick expires a short hold and holds one
//! mail per due notice in the outbox: "your hold ended" for the expired hold, the 24 h
//! then the 2 h reminder for the accepted booking. A repeat tick adds nothing, and the
//! per-minute plugin ticker runs the `intake.tick` job. Nothing is sent (held mail).
#![cfg(all(feature = "intake", feature = "mail"))]

mod intake_kit;
use crate::rig;

use std::sync::Arc;

use intake_kit::{count, form, guest, rules, save_rules, HOUR};
use lilith_plugin_intake::request::{Notice, Request};
use lilithd::wire::intake::tick::{render, run, Ticked};
use lilithd::wire::now_ms;
use rig::{parse, Rig, Who};
use serde_json::{json, Value};

async fn ask(r: &Rig, email: &str, start: i64) -> String {
    let mut b = form(r, "request").await;
    b["email"] = json!(email);
    b["name"] = json!("Nocturne Guest");
    b["start_ms"] = json!(start.to_string());
    b["end_ms"] = json!((start + 2 * HOUR).to_string());
    let (code, v) = guest(r, "POST", "/p/intake/request", Some(&b)).await;
    assert_eq!(code, 202, "{v}");
    let q = "SELECT id FROM intake_requests WHERE email = ?1";
    let st = &r.booted.state.store;
    st.read(|c| c.one::<(String,)>(q, [email])).unwrap().0
}

async fn act(r: &Rig, owner: &Who, id: &str, action: &str, body: Value) {
    let url = format!("/p/intake/admin/requests/{id}/{action}");
    let (code, _, text) = r
        .call("POST", &url, Some(owner), true, Some(&body.to_string()))
        .await;
    assert_eq!(code, 200, "{text}");
    let _ = parse(&text);
}

fn tick(r: &Rig, at: i64) -> Ticked {
    run(
        &r.booted.state.store,
        &r.booted.wiring,
        Arc::new(move || at),
    )
    .unwrap()
}

fn held(r: &Rig, key: &str) -> i64 {
    let q =
        format!("SELECT COUNT(*) FROM mail_outbox WHERE idem_key = '{key}' AND status = 'held'");
    count(r, &q)
}

#[tokio::test]
async fn s8_hold_expires_and_reminders_are_held_once() {
    let (r, owner) = intake_kit::rig();
    r.booted.state.plugins.enable("mail").unwrap();
    let mut s = rules("00:00", "23:59", 60);
    s["requests"] = json!({ "enabled": true, "lead_hours": 0, "horizon_months": 12,
        "hold_days": 5, "max_open_per_email": 3, "per_email_hour": 3, "per_day": 3,
        "buffer_minutes": 0, "max_hours": 12, "days": "mon,tue,wed,thu,fri,sat,sun",
        "blackouts": "" });
    save_rules(&r, &owner, &s).await;

    let start = (now_ms() / HOUR + 72) * HOUR;
    let a = ask(&r, "ada@nocturne.example", start).await;
    act(&r, &owner, &a, "accept", json!({})).await;
    let b = ask(&r, "bea@nocturne.example", start + 24 * HOUR).await;
    act(&r, &owner, &b, "hold", json!({ "hold_days": 1 })).await;

    // 23 h before: the one-day hold is long gone, the 24 h window is open.
    let t = tick(&r, start - 23 * HOUR);
    assert_eq!(
        t,
        Ticked {
            expired: 1,
            mailed: 2
        },
        "{t:?}"
    );
    assert_eq!(held(&r, &format!("intake-expired-{b}-0")), 1);
    assert_eq!(held(&r, &format!("intake-remind-{a}-24")), 1);
    assert_eq!(
        tick(&r, start - 23 * HOUR),
        Ticked::default(),
        "a repeat adds nothing"
    );

    // 1 h before: only the 2 h reminder, once.
    assert_eq!(
        tick(&r, start - HOUR),
        Ticked {
            expired: 0,
            mailed: 1
        }
    );
    assert_eq!(held(&r, &format!("intake-remind-{a}-2")), 1);
    assert_eq!(tick(&r, start - HOUR), Ticked::default());
    let all = "SELECT COUNT(*) FROM mail_outbox";
    assert_eq!(count(&r, all), 4, "three notices + the accept confirmation");
    let sent = "SELECT COUNT(*) FROM mail_outbox WHERE status != 'held'";
    assert_eq!(count(&r, sent), 0, "nothing is sent");

    // The per-minute ticker runs the job (real clock: nothing due, it still runs).
    let st = &r.booted.state;
    let q = lilithd::wire::queue(&st.store);
    let ran = lilithd::wire::tick(&st.plugins, &q, now_ms()).unwrap();
    assert!(ran >= 1, "intake.tick ran: {ran}");
}

#[test]
fn reminder_text_is_in_venue_time() {
    let start = 1_781_366_400_000; // 2026-06-13 16:00 UTC = 12:00 in New York
    let request: Request = serde_json::from_value(json!({
        "id": "r1", "email": "ada@nocturne.example", "name": "Ada", "details": { "venue": "Pier 9" },
        "source": "", "flagged": false, "start_ms": start, "end_ms": start + HOUR,
        "day": "2026-06-13", "tz": "America/New_York", "status": "accepted",
        "hold_until_ms": 0, "override_ok": false, "created_ms": 0 }))
    .unwrap();
    let n = Notice {
        kind: "remind",
        hours: 2,
        request,
    };
    let (subject, body) = render(&n, "the charter");
    assert_eq!(subject, "Reminder: the charter Sat 13 Jun 2026");
    assert!(body.contains("Hi Ada,"), "{body}");
    assert!(body.contains("(12:00 America/New_York)"), "{body}");
    assert!(body.contains("Pier 9"), "{body}");
}
