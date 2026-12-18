//! A1-08 cancel policy routes: a draft stays private, publish needs a fresh step-up, a
//! booked seat keeps the version it accepted.

mod common;

use super::web_prices::{go, DRAFT};
use lilith_plugin_runs::tx::Ask;

fn hold(g: &Rig, run: &str, dep: &str) -> lilith_plugin_runs::Seat {
    let a = Ask {
        dependent: dep.into(),
        ..Ask::default()
    };
    g.r.hold(run, dep.split('-').next().unwrap(), &a).unwrap()
}
use common::*;

#[tokio::test]
async fn a_draft_stays_private_and_publish_needs_a_fresh_step_up() {
    let g = rig();
    let app = g.app();
    let (c, v) = go(&app, "PUT", "/api/admin/policy", "admin", DRAFT).await;
    assert_eq!(
        (c, &v["data"]["version"], &v["data"]["published"]),
        (200, &2.into(), &false.into())
    );
    assert_eq!(
        g.r.public_policy().unwrap(),
        None,
        "a draft is never public"
    );
    let publish = r#"{"version": 2}"#;
    let (c, v) = go(&app, "POST", "/api/admin/policy/publish", "admin", publish).await;
    assert_eq!((c, v["error"].as_str()), (403, Some("step_up")));
    assert_eq!(g.r.public_policy().unwrap(), None);
    let (c, v) = go(&app, "POST", "/api/admin/policy/publish", "owner", publish).await;
    assert_eq!((c, &v["data"]["published"]), (200, &true.into()));
    assert_eq!(g.r.public_policy().unwrap().map(|p| p.0), Some(2));
    // A seat booked under 2 keeps 2 when 3 is published.
    let run = g.open_run();
    let s = hold(&g, &run, "ana-kid1");
    go(&app, "PUT", "/api/admin/policy", "admin", DRAFT).await;
    let (c, _) = go(
        &app,
        "POST",
        "/api/admin/policy/publish",
        "owner",
        r#"{"version": 3}"#,
    )
    .await;
    assert_eq!(c, 200);
    assert_eq!(g.r.accepted_policy(&s.id).unwrap(), 2);
    assert_eq!(
        g.r.accepted_policy(&hold(&g, &run, "bo-kid1").id).unwrap(),
        3
    );
    let (c, _) = go(
        &app,
        "POST",
        "/api/admin/policy/publish",
        "owner",
        r#"{"version": 9}"#,
    )
    .await;
    assert_eq!(c, 404, "no such version");
}
