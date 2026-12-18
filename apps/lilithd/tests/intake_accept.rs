//! OH-30: accepting a request consumes the intake outbox row. The calendar gets one
//! confirmed entry (served in the ICS feed) and mail gets one held confirmation (a human
//! releases it; nothing is sent). A replay from cursor 0 changes nothing; cancelling
//! the request cancels the entry.
#![cfg(all(feature = "intake", feature = "calendar", feature = "mail"))]

mod intake_kit;
use crate::rig;

use intake_kit::{count, form, guest, rules, save_rules, HOUR};
use lilithd::wire::{intake::accept::Accepts, now_ms};
use serde_json::json;

fn entry(r: &rig::Rig, id: &str) -> (i64, String, i64) {
    let q = "SELECT COUNT(*), COALESCE(MAX(status), ''), COALESCE(MAX(seq), -1)
             FROM calendar_entries WHERE uid = ?1";
    let st = &r.booted.state.store;
    let uid = format!("intake-request-{id}");
    st.read(|c| c.one::<(i64, String, i64)>(q, [uid])).unwrap()
}

#[tokio::test]
async fn accept_writes_a_calendar_entry_and_a_held_mail_once() {
    let (r, owner) = intake_kit::rig();
    for id in ["calendar", "mail"] {
        r.booted.state.plugins.enable(id).unwrap();
    }
    let mut s = rules("00:00", "23:59", 60);
    s["requests"] = json!({ "enabled": true, "lead_hours": 0, "horizon_months": 12,
        "hold_days": 5, "max_open_per_email": 3, "per_email_hour": 3, "per_day": 3,
        "buffer_minutes": 0, "max_hours": 12, "days": "mon,tue,wed,thu,fri,sat,sun",
        "blackouts": "" });
    save_rules(&r, &owner, &s).await;

    let start = (now_ms() / HOUR + 72) * HOUR;
    let mut b = form(&r, "request").await;
    b["email"] = json!("ada@nocturne.example");
    b["name"] = json!("Ada Nocturne");
    b["start_ms"] = json!(start.to_string());
    b["end_ms"] = json!((start + 2 * HOUR).to_string());
    let (code, v) = guest(&r, "POST", "/p/intake/request", Some(&b)).await;
    assert_eq!(code, 202, "{v}");
    let st = &r.booted.state.store;
    let q = "SELECT id FROM intake_requests";
    let id = st.read(|c| c.one::<(String,)>(q, [])).unwrap().0;
    assert_eq!(entry(&r, &id).0, 0, "nothing before the accept");

    let url = format!("/p/intake/admin/requests/{id}/accept");
    let (code, _, text) = r.call("POST", &url, Some(&owner), true, Some("{}")).await;
    assert_eq!(code, 200, "{text}");

    assert_eq!(entry(&r, &id), (1, "confirmed".into(), 0));
    let held = "SELECT COUNT(*) FROM mail_outbox WHERE idem_key LIKE 'intake-accept-%'
                AND status = 'held'";
    assert_eq!(count(&r, held), 1, "one held confirmation");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM mail_outbox"), 1);

    // Replay the whole outbox from a fresh cursor: nothing new, no SEQUENCE bump.
    let again = Accepts::new(st, &r.booted.wiring).relay(now_ms()).unwrap();
    assert_eq!((again.entries, again.mails), (0, 0), "{again:?}");
    assert_eq!(entry(&r, &id), (1, "confirmed".into(), 0));
    assert_eq!(count(&r, "SELECT COUNT(*) FROM mail_outbox"), 1);

    // Cancelling the accepted request cancels the entry (kept, STATUS:CANCELLED).
    let url = format!("/p/intake/admin/requests/{id}/cancel");
    let (code, _, text) = r.call("POST", &url, Some(&owner), true, Some("{}")).await;
    assert_eq!(code, 200, "{text}");
    assert_eq!(entry(&r, &id), (1, "cancelled".into(), 1));
    let again = Accepts::new(st, &r.booted.wiring).relay(now_ms()).unwrap();
    assert_eq!(
        again.entries, 0,
        "a replay never confirms a cancelled request"
    );
    assert_eq!(entry(&r, &id).1, "cancelled");
}
