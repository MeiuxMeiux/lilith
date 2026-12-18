//! DD-42 live nav badge: `GET /admin/badge/{todo|unconfirmed|unpaid}` counts live seats on
//! runs that have not ended (the shell shows `todo` on Trips); runs.manage, else 403.

mod common;

use common::*;
use lilith_plugin_runs::tx::Ask;
use serde_json::{json, Value};

async fn n(app: &axum::Router, src: &str, user: &str) -> (u16, Value) {
    let (c, v) = web::call(app, "GET", &format!("/admin/badge/{src}"), user, "").await;
    (c.as_u16(), v)
}

#[tokio::test]
async fn badges_count_unconfirmed_and_unpaid_seats_for_staff_only() {
    let g = rig();
    g.r.set_config("list_cents", "15000").unwrap();
    let run = g.open_run();
    let app = g.app();
    assert_eq!(
        n(&app, "todo", "admin").await,
        (200, json!({"ok": true, "count": 0}))
    );
    let ask = |d: &str| Ask {
        dependent: d.into(),
        ..Default::default()
    };
    let a = g.r.hold(&run, "ana", &ask("ana-kid1")).unwrap().id;
    g.r.hold(&run, "ana", &ask("ana-kid2")).unwrap();
    g.pass("ana-kid1");
    assert_eq!(g.r.confirm(&a, "ana").unwrap().state, "confirmed");
    for (src, want) in [("unconfirmed", 1), ("unpaid", 1), ("todo", 2)] {
        assert_eq!(n(&app, src, "admin").await.1["count"], json!(want), "{src}");
    }
    g.r.mark(&a, "cash", None, "", "admin").unwrap();
    assert_eq!(
        n(&app, "unpaid", "admin").await.1["count"],
        json!(0),
        "paid in full"
    );
    assert_eq!(n(&app, "todo", "ana").await.0, 403);
    assert_eq!(n(&app, "todo", "").await.0, 401);
    assert_eq!(n(&app, "nope", "admin").await.0, 404);
    g.set(NOW + 30 * DAY);
    assert_eq!(
        n(&app, "todo", "admin").await.1["count"],
        json!(0),
        "ended runs drop off"
    );
}
