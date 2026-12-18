//! The confirm gate: `confirmed` only when every requirement says yes at the run's start,
//! enforced in the transaction (direct API and HTTP: 409 + audit), override with reason.

mod common;

use common::*;
use lilith_plugin_runs::tx::Ask;
use lilith_plugin_runs::Error;

#[test]
fn every_provider_must_say_yes_at_the_run_date() {
    let g = rig();
    let run = g.open_run();
    let starts = g.r.run(&run).unwrap().starts_ms;
    let s =
        g.r.hold(
            &run,
            "ana",
            &Ask {
                dependent: "ana-kid1".into(),
                ..Ask::default()
            },
        )
        .unwrap();
    g.waiver.yes.lock().unwrap().insert("ana-kid1".into());
    match g.r.confirm(&s.id, "ana") {
        Err(Error::Gate(no)) => assert_eq!(no, vec!["membership".to_string()]),
        other => panic!("{other:?}"),
    }
    assert_eq!(g.r.seat(&s.id).unwrap().state, "pending_checks");
    assert!(g.waiver.asked.lock().unwrap().iter().all(|a| *a == starts));
    let au = g.audit.lock().unwrap().clone();
    assert_eq!(au.last().unwrap().1, "runs.confirm.refused");
    g.set(NOW + DAY);
    assert_eq!(g.r.seats_left(&run).unwrap().0, 9, "pending keeps its seat");
    g.pass("ana-kid1");
    assert_eq!(g.r.confirm(&s.id, "ana").unwrap().state, "confirmed");
    assert_eq!(g.audit.lock().unwrap().last().unwrap().1, "runs.confirm");
    assert!(matches!(g.r.confirm(&s.id, "ana"), Err(Error::State)));
}

#[test]
fn override_needs_a_reason_and_is_audited() {
    let g = rig();
    let run = g.open_run();
    let s =
        g.r.hold(
            &run,
            "bo",
            &Ask {
                dependent: "bo-kid1".into(),
                ..Ask::default()
            },
        )
        .unwrap();
    assert!(matches!(
        g.r.override_confirm(&s.id, "admin", "ok"),
        Err(Error::Invalid(_))
    ));
    let c =
        g.r.override_confirm(&s.id, "admin", "verified by phone")
            .unwrap();
    assert_eq!(c.state, "confirmed");
    let au = g.audit.lock().unwrap().clone();
    assert_eq!(au.last().unwrap().1, "runs.override");
    assert!(au.last().unwrap().2.contains("waiver"));
}

#[tokio::test]
async fn http_confirm_is_409_when_a_provider_says_no() {
    let g = rig();
    let run = g.open_run();
    let app = g.app();
    let body = r#"{"dependent": "cy-kid1"}"#;
    let (c, v) = web::call(&app, "POST", &format!("/api/runs/{run}/hold"), "cy", body).await;
    assert_eq!(c, 200, "{v}");
    let seat = v["data"]["id"].as_str().unwrap().to_string();
    for c in [
        "waiver",
        "venue_member",
        "venue_waiver",
        "emergency",
        "pickup",
    ] {
        g.r.set_check(&seat, c, true, "", "staff1").unwrap();
    }
    let (c, v) = web::call(
        &app,
        "POST",
        &format!("/api/seats/{seat}/confirm"),
        "cy",
        "",
    )
    .await;
    assert_eq!(
        (c.as_u16(), v["error"].as_str()),
        (409, Some("requirements"))
    );
    let ev = g.r.seat_events(&seat).unwrap();
    assert_eq!(
        ev.last().unwrap().0,
        "gate_refused",
        "checks green: the provider said no"
    );
    let (c, _) = web::call(
        &app,
        "POST",
        &format!("/api/seats/{seat}/confirm"),
        "dee",
        "",
    )
    .await;
    assert_eq!(c, 404, "another guardian's seat");
    let au = g.audit.lock().unwrap().clone();
    assert_eq!(
        au.len(),
        6,
        "five check toggles + one refusal; the 404 adds none"
    );
    assert_eq!(au.last().unwrap().1, "runs.confirm.refused");
}
