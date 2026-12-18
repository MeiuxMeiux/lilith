//! Member confirm goes through the checks gate: an unmet required check is a 409 naming the
//! checks, the seat parks in `pending_checks`, the refusal is audited, and a member has no
//! way to override (the reasoned override is staff-only; a reason in the body is ignored).

mod common;

use common::*;
use lilith_plugin_runs::tx::Ask;
use serde_json::Value;

const CHECKS: [&str; 5] = [
    "waiver",
    "venue_member",
    "venue_waiver",
    "emergency",
    "pickup",
];

async fn post(app: &axum::Router, uri: &str, user: &str, body: &str) -> (u16, Value) {
    let (c, v) = web::call(app, "POST", uri, user, body).await;
    (c.as_u16(), v)
}

fn seat(g: &Rig, run: &str) -> String {
    let a = Ask {
        dependent: "ana-kid1".into(),
        ..Ask::default()
    };
    g.r.hold(run, "ana", &a).unwrap().id
}

#[tokio::test]
async fn member_confirm_with_an_unmet_required_check_is_409_audited_and_not_overridable() {
    let g = rig();
    let run = g.open_run();
    let s = seat(&g, &run);
    g.pass("ana-kid1");
    let app = g.app();
    let uri = format!("/api/seats/{s}/confirm");
    let (c, v) = post(&app, &uri, "ana", "").await;
    assert_eq!((c, v["error"].as_str()), (409, Some("requirements")), "{v}");
    assert_eq!(v["unmet"].as_array().unwrap().len(), 5, "{v}");
    assert_eq!(g.r.seat(&s).unwrap().state, "pending_checks");
    let last = g.audit.lock().unwrap().last().unwrap().clone();
    assert_eq!(
        (last.0.as_str(), last.1.as_str()),
        ("ana", "runs.confirm.refused")
    );
    let why = r#"{"reason": "my kid is fine, trust me"}"#;
    let (c, _) = post(&app, &uri, "ana", why).await;
    assert_eq!(c, 409, "a reason in the member body changes nothing");
    let over = format!("/api/admin/seats/{s}/override");
    let (c, _) = post(&app, &over, "ana", why).await;
    assert_eq!(c, 403, "a member cannot use the staff override");
    assert_eq!(g.r.seat(&s).unwrap().state, "pending_checks");
}

#[tokio::test]
async fn member_confirm_goes_through_once_every_required_check_is_green() {
    let g = rig();
    let run = g.open_run();
    let s = seat(&g, &run);
    g.pass("ana-kid1");
    for c in CHECKS {
        g.r.set_check(&s, c, true, "", "staff1").unwrap();
    }
    let app = g.app();
    let (c, v) = post(&app, &format!("/api/seats/{s}/confirm"), "ana", "").await;
    assert_eq!(
        (c, v["data"]["state"].as_str()),
        (200, Some("confirmed")),
        "{v}"
    );
}

#[tokio::test]
async fn a_parked_seat_confirms_after_staff_turn_the_checks_green() {
    let g = rig();
    let run = g.open_run();
    let s = seat(&g, &run);
    g.pass("ana-kid1");
    let app = g.app();
    let uri = format!("/api/seats/{s}/confirm");
    assert_eq!(post(&app, &uri, "ana", "").await.0, 409);
    for c in CHECKS {
        g.r.set_check(&s, c, true, "", "staff1").unwrap();
    }
    let (c, v) = post(&app, &uri, "ana", "").await;
    assert_eq!(
        (c, v["data"]["state"].as_str()),
        (200, Some("confirmed")),
        "{v}"
    );
}
