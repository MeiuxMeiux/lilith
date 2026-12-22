//! One bus, two bookers (wire::one_bus): a scheduled run refuses a charter and a held
//! charter refuses a run, over the real wiring; the ends may touch (buffer included),
//! midnight does not hide an overlap and a cancelled run frees the time (the race:
//! one_bus_race.rs).
#![cfg(all(feature = "runs", feature = "intake"))]

#[path = "intake_kit/mod.rs"]
pub mod intake_kit;
use crate::rig;

use intake_kit::{form, guest, rules, save_rules, HOUR};
use lilith_plugin_runs::{sched::Template, Error, Runs};
use lilithd::wire::{now_ms, runs};
use rig::{parse, Rig, Who};
use serde_json::{json, Value};

pub const DAY: i64 = 24 * HOUR;

/// Both plugins on, 4 h minimum, `buffer` minutes; UTC midnight `days` ahead.
pub async fn bus(buffer: i64) -> (Rig, Who, Runs, i64) {
    let (r, owner) = intake_kit::rig();
    r.booted.state.plugins.enable("runs").unwrap();
    let mut s = rules("00:00", "23:59", 60);
    s["requests"] = json!({ "enabled": true, "lead_hours": 0, "per_day": 10, "min_hours": 4,
        "max_open_per_email": 20, "per_email_hour": 60, "buffer_minutes": buffer });
    save_rules(&r, &owner, &s).await;
    let svc = runs::service(&r.booted.state.store).unwrap();
    (r, owner, svc, (now_ms() / DAY + 5) * DAY)
}

/// `YYYY-MM-DD` of UTC ms.
pub fn date(r: &Rig, ms: i64) -> String {
    let st = &r.booted.state.store;
    let q = "SELECT date(?1 / 1000, 'unixepoch')";
    st.read(|c| c.one::<(String,)>(q, [ms])).unwrap().0
}

/// A 4 h run starting `min` minutes after UTC midnight of `d`.
pub fn run(svc: &Runs, d: &str, min: u32) -> Result<Vec<String>, Error> {
    let id = svc.add_template(&Template {
        name: "Nocturne".into(),
        weekdays: (0..7).collect(),
        start_min: min,
        block_min: Some(240),
        from_day: d.into(),
        to_day: d.into(),
        skip: vec![],
        tz: "UTC".into(),
        active: true,
    })?;
    svc.generate(&id)
}

pub async fn ask(r: &Rig, start: i64, end: i64) -> (u16, Value) {
    let mut b = form(r, "request").await;
    b["email"] = json!("ada@nocturne.example");
    b["name"] = json!("Nocturne Guest");
    b["start_ms"] = json!(start.to_string());
    b["end_ms"] = json!(end.to_string());
    guest(r, "POST", "/p/intake/request", Some(&b)).await
}

pub fn newest(r: &Rig) -> String {
    let q = "SELECT id FROM intake_requests ORDER BY rowid DESC LIMIT 1";
    let st = &r.booted.state.store;
    st.read(|c| c.one::<(String,)>(q, ())).unwrap().0
}

async fn hold(r: &Rig, who: &Who, id: &str, over: bool) -> (u16, Value) {
    let url = format!("/p/intake/admin/requests/{id}/hold");
    let b = json!({ "override": over }).to_string();
    let (code, _, t) = r.call("POST", &url, Some(who), true, Some(&b)).await;
    (code, parse(&t))
}

#[tokio::test]
async fn a_run_refuses_a_charter_until_it_is_clear_or_cancelled() {
    let (r, owner, svc, d) = bus(60).await;
    let id = run(&svc, &date(&r, d), 22 * 60).unwrap().remove(0); // 22:00 to 02:00
    let end = d + 26 * HOUR;
    let taken = |x: (u16, Value)| assert_eq!((x.0, &x.1["error"]), (409, &json!("intake.taken")));
    taken(ask(&r, end - HOUR, end + 3 * HOUR).await);
    taken(ask(&r, end + HOUR - 1, end + 5 * HOUR).await);
    let (code, v) = ask(&r, end + HOUR, end + 5 * HOUR - 1).await;
    assert_eq!((code, &v["error"]), (422, &json!("intake.too_short")));
    assert_eq!(
        ask(&r, end + HOUR, end + 5 * HOUR).await.0,
        202,
        "back to back"
    );
    let q = "UPDATE runs_items SET cancelled = 1 WHERE id = ?1";
    let st = &r.booted.state.store;
    st.write(|c| c.execute(q, [&id])).unwrap();
    assert_eq!(
        ask(&r, end - HOUR, end + 3 * HOUR).await.0,
        202,
        "cancelled"
    );
    let lead = newest(&r);
    run(&svc, &date(&r, d), 22 * 60 + 1).unwrap();
    taken(hold(&r, &owner, &lead, false).await);
    assert_eq!(hold(&r, &owner, &lead, true).await.0, 200, "owner override");
}

#[tokio::test]
async fn a_held_charter_refuses_a_run_and_a_plain_lead_does_not() {
    let (r, owner, svc, d) = bus(0).await;
    assert_eq!(ask(&r, d + 22 * HOUR, d + 26 * HOUR).await.0, 202);
    let next = d + DAY;
    run(&svc, &date(&r, next), 2 * 60).unwrap(); // back to back with the lead's end
    assert_eq!(hold(&r, &owner, &newest(&r), false).await.0, 200);
    assert!(matches!(
        run(&svc, &date(&r, next), 60),
        Err(Error::Overlap(_))
    ));
    assert!(matches!(
        run(&svc, &date(&r, d), 19 * 60),
        Err(Error::Overlap(_))
    ));
    run(&svc, &date(&r, d), 18 * 60).unwrap();
}
