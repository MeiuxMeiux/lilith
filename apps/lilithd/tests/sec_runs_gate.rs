//! DD-17 (threat: gate bypass): a member with a real seat tries every shortcut past the
//! requirements gate. Each is refused, the seat never reaches `confirmed`, and the
//! refusal is audited.
//! - Booking switch off: a hold is refused.
//! - Member confirm with requirements unmet (waiver, emergency contact, pickup, ...): 409
//!   `requirements` + a `runs.confirm.refused` audit row; still refused after payment.
//! - Member calls the staff confirm, override, paid mark and board bulk confirm: refused.
//! - A cancelled seat cannot be confirmed; a forged waitlist offer cannot be accepted.
#![cfg(all(
    feature = "household",
    feature = "waivers",
    feature = "runs",
    feature = "crew"
))]

#[path = "sec_runs_kit/mod.rs"]
mod kit;
use crate::rig;

use kit::{boot, hold, kid, ok, open_run, user};
use rig::{parse, Rig};

fn one(r: &Rig, q: &str, p: &str) -> String {
    let st = &r.booted.state.store;
    st.read(|c| Ok(c.one::<(String,)>(q, [p])?.0)).unwrap()
}

fn refusals(r: &Rig) -> String {
    let q = "SELECT CAST(COUNT(*) AS TEXT) FROM audit_log WHERE action = ?1";
    one(r, q, "runs.confirm.refused")
}

#[tokio::test]
async fn no_shortcut_confirms_a_seat() {
    let r = boot();
    let owner = r.owner();
    let a = user(&r, &owner, "Ada Nocturne", "member");
    let dep = kid(&r, &a, "Nocturne-gate").await;
    let run = open_run(&r, &owner, 10).await;
    let state = |seat: &str| one(&r, "SELECT state FROM runs_seats WHERE id = ?1", seat);

    let sw = "/admin/api/switches/booking.enabled";
    ok(&r, "PUT", sw, &owner, Some(r#"{"on":false}"#), 200).await;
    let url = format!("/p/runs/api/runs/{run}/hold");
    let body = format!(r#"{{"dependent":"{dep}"}}"#);
    let (code, _, t) = r.call("POST", &url, Some(&a), true, Some(&body)).await;
    assert!(code / 100 == 4, "booking off still holds: {code} {t}");
    ok(&r, "PUT", sw, &owner, Some(r#"{"on":true}"#), 200).await;

    let seat = hold(&r, &a, &run, &dep).await;
    let confirm = format!("/p/runs/api/seats/{seat}/confirm");
    let before = refusals(&r);
    let (code, _, t) = r.call("POST", &confirm, Some(&a), true, None).await;
    assert_eq!(code, 409, "{t}");
    assert_eq!(parse(&t)["error"], "requirements", "{t}");
    assert_ne!(before, refusals(&r), "refusal audited");
    let parked = state(&seat); // a refused confirm parks the seat (pending_checks)
    assert_ne!(parked, "confirmed");

    let admin = format!("/p/runs/api/admin/seats/{seat}");
    let tries = [
        (format!("{admin}/confirm"), "{}".to_string()),
        (
            format!("{admin}/override"),
            r#"{"reason":"I am the admin now"}"#.into(),
        ),
        (
            format!("{admin}/paid"),
            r#"{"method":"cash","cents":0,"note":"x"}"#.into(),
        ),
        (format!("{admin}/checks/waiver"), r#"{"ok":true}"#.into()),
        (
            format!("/p/runs/api/admin/runs/{run}/board/confirm"),
            format!(r#"{{"seats":["{seat}"]}}"#),
        ),
        (
            format!("/p/runs/api/admin/runs/{run}/board/bulk"),
            format!(r#"{{"seats":["{seat}"],"op":"confirm"}}"#),
        ),
    ];
    for (u, b) in &tries {
        let (code, _, t) = r.call("POST", u, Some(&a), true, Some(b)).await;
        assert!(code / 100 == 4, "member reached {u}: {code} {t}");
        assert_eq!(state(&seat), parked, "{u} moved the seat");
    }

    let paid = format!("{admin}/paid");
    let cash = r#"{"method":"cash","cents":10000,"note":"Nocturne desk"}"#;
    ok(&r, "POST", &paid, &owner, Some(cash), 200).await;
    let (code, _, t) = r.call("POST", &confirm, Some(&a), true, None).await;
    assert_eq!(code, 409, "paid is not signed: {t}");
    assert_ne!(state(&seat), "confirmed");

    let cancel = format!("/p/runs/api/seats/{seat}/cancel");
    let (code, _, t) = r.call("POST", &cancel, Some(&a), true, None).await;
    assert_eq!(code, 200, "{t}");
    let (code, _, t) = r.call("POST", &confirm, Some(&a), true, None).await;
    assert!(code / 100 == 4, "cancelled seat confirmed: {code} {t}");
    let forged = "/p/runs/api/waitlist/01M9AAAAAAAAAAAAAAAAAAAAAA/accept";
    let (code, _, t) = r.call("POST", forged, Some(&a), true, None).await;
    assert!(code / 100 == 4, "forged offer: {code} {t}");
    assert_ne!(state(&seat), "confirmed");
}
