//! BK-10 S11 through lilithd (BK-12): the owner moves an accepted booking an hour later
//! with a 10-minute undo window. The change trail has one reschedule row, the calendar
//! keeps ONE event (same uid) at SEQUENCE+1, undo restores the first request and time
//! (SEQUENCE+1 again), both moves are on the audit chain, and a member cannot correct.
#![cfg(all(feature = "intake", feature = "calendar"))]

mod intake_kit;
use crate::rig;

use intake_kit::{count, form, guest, member, rules, save_rules, HOUR};
use lilith_kernel::audit::{verify, Verdict};
use lilithd::wire::now_ms;
use rig::{parse, Rig, Who};
use serde_json::{json, Value};

async fn post(r: &Rig, who: &Who, url: &str, body: Value) -> (u16, Value) {
    let b = body.to_string();
    let (code, _, text) = r.call("POST", url, Some(who), true, Some(&b)).await;
    let v = if text.is_empty() {
        Value::Null
    } else {
        parse(&text)
    };
    (code, v)
}

fn entry(r: &Rig, id: &str) -> (i64, i64, String, i64) {
    let q = "SELECT COUNT(*), COALESCE(MAX(start_ms), 0), COALESCE(MAX(status), ''),
             COALESCE(MAX(seq), -1) FROM calendar_entries WHERE uid = ?1";
    let st = &r.booted.state.store;
    let uid = format!("intake-request-{id}");
    st.read(|c| c.one::<(i64, i64, String, i64)>(q, [uid]))
        .unwrap()
}

fn status(r: &Rig, id: &str) -> String {
    let q = "SELECT status FROM intake_requests WHERE id = ?1";
    let st = &r.booted.state.store;
    st.read(|c| c.one::<(String,)>(q, [id])).unwrap().0
}

#[tokio::test]
async fn s11_reschedule_then_undo_keeps_one_event_and_audits_both() {
    let (r, owner) = intake_kit::rig();
    r.booted.state.plugins.enable("calendar").unwrap();
    let mut s = rules("00:00", "23:59", 60);
    s["requests"] = json!({ "enabled": true, "lead_hours": 0, "horizon_months": 12,
        "hold_days": 5, "max_open_per_email": 3, "per_email_hour": 3, "per_day": 2,
        "buffer_minutes": 0, "max_hours": 12, "days": "mon,tue,wed,thu,fri,sat,sun",
        "blackouts": "" });
    save_rules(&r, &owner, &s).await;
    let start = (now_ms() / HOUR + 72) * HOUR;
    let mut b = form(&r, "request").await;
    b["email"] = json!("ada@nocturne.example");
    b["name"] = json!("Nocturne Guest");
    b["start_ms"] = json!(start.to_string());
    b["end_ms"] = json!((start + 2 * HOUR).to_string());
    let (code, v) = guest(&r, "POST", "/p/intake/request", Some(&b)).await;
    assert_eq!(code, 202, "{v}");
    let q = "SELECT id FROM intake_requests";
    let a = r
        .booted
        .state
        .store
        .read(|c| c.one::<(String,)>(q, []))
        .unwrap()
        .0;
    let base = format!("/p/intake/admin/requests/{a}");
    let (c, v) = post(&r, &owner, &format!("{base}/accept"), json!({})).await;
    assert_eq!(c, 200, "{v}");
    assert_eq!(entry(&r, &a), (1, start, "confirmed".into(), 0));

    let fix = json!({ "start_ms": start + HOUR, "end_ms": start + 3 * HOUR,
        "note": "band runs late", "undo_minutes": 10 });
    let mate = member(&r, &owner, "Nocturne Member", "member");
    let (c, _) = post(&r, &mate, &format!("{base}/correct"), fix.clone()).await;
    assert_eq!(c, 403, "a member cannot correct");
    let (c, v) = post(&r, &owner, &format!("{base}/correct"), fix).await;
    assert_eq!(c, 200, "{v}");
    let moved = v["id"].as_str().unwrap().to_string();
    assert_eq!(
        (status(&r, &a), status(&r, &moved)),
        ("cancelled".into(), "accepted".into())
    );
    assert_eq!(
        entry(&r, &a),
        (1, start + HOUR, "confirmed".into(), 1),
        "same uid, SEQUENCE+1"
    );
    assert_eq!(
        count(&r, "SELECT COUNT(*) FROM calendar_entries"),
        1,
        "one event"
    );

    let url = format!("/p/intake/admin/requests/{moved}/changes");
    let (c, _, t) = r.call("GET", &url, Some(&owner), false, None).await;
    let rows = parse(&t)["changes"].clone();
    assert_eq!((c, rows.as_array().map(Vec::len)), (200, Some(1)), "{t}");
    assert_eq!(rows[0]["kind"], "reschedule");
    assert_eq!(rows[0]["note"], "band runs late");

    let undo = format!("/p/intake/admin/requests/{moved}/undo-change");
    let (c, v) = post(&r, &owner, &undo, json!({})).await;
    assert_eq!((c, v["id"].as_str()), (200, Some(a.as_str())), "{v}");
    assert_eq!(
        (status(&r, &a), status(&r, &moved)),
        ("accepted".into(), "cancelled".into())
    );
    assert_eq!(
        entry(&r, &a),
        (1, start, "confirmed".into(), 2),
        "restored, SEQUENCE+1"
    );
    let (c, _) = post(&r, &owner, &undo, json!({})).await;
    assert_eq!(c, 422, "nothing left to undo");

    let q = "SELECT COUNT(*) FROM audit_log WHERE action IN
             ('intake.request.correct', 'intake.request.undo_change')";
    assert_eq!(count(&r, q), 2, "both moves audited");
    let st = &r.booted.state.store;
    assert!(
        matches!(verify(st).unwrap(), Verdict::Intact { .. }),
        "chain"
    );
}
