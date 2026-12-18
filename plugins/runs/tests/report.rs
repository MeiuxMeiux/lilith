//! Reports (DD-13): runs, money, paid state by method, balances, checks, waivers, waitlist,
//! no-shows, credits; JSON + CSV routes (staff only, formula signs defused, no sealed field).

mod common;

use common::*;
use lilith_plugin_runs::tx::Ask;
use serde_json::{json, Value};

fn hold(g: &Rig, run: &str, dep: &str) -> String {
    let a = Ask {
        dependent: dep.into(),
        ..Ask::default()
    };
    g.r.hold(run, "ana", &a).unwrap().id
}

/// Two seats on one Nocturne run: one passed + confirmed + part-paid cash, one formula-named.
fn setup() -> (Rig, String, String) {
    let g = rig();
    let run = g.open_run();
    let a = hold(&g, &run, "ana-kid1");
    hold(&g, &run, "=HYPERLINK(1)");
    g.pass("ana-kid1");
    for c in [
        "waiver",
        "venue_member",
        "venue_waiver",
        "emergency",
        "pickup",
    ] {
        g.r.set_check(&a, c, true, "", "staff1").unwrap();
    }
    g.r.confirm(&a, "staff1").unwrap();
    g.r.mark(&a, "cash", Some(4000), "at pickup", "staff1")
        .unwrap();
    (g, run, a)
}

#[test]
fn tables_count_seats_money_and_missing_checks() {
    let (g, run, a) = setup();
    let t = g.r.report("runs", 0, i64::MAX).unwrap();
    assert_eq!(t.rows.len(), 1);
    assert_eq!(
        (
            t.rows[0][0].clone(),
            t.rows[0][3].clone(),
            t.rows[0][5].clone()
        ),
        (json!(run), json!(1), json!(1))
    );
    let t = g.r.report("revenue", 0, i64::MAX).unwrap();
    assert_eq!(t.rows, vec![vec![json!("cash"), json!(1), json!(4000)]]);
    let t = g.r.report("paid", 0, i64::MAX).unwrap();
    assert_eq!(
        t.rows,
        vec![vec![json!("partial"), json!("cash"), json!(1), json!(4000)]]
    );
    let t = g.r.report("balances", 0, i64::MAX).unwrap();
    assert_eq!((t.rows.len(), t.rows[0][0].clone()), (1, json!(a)));
    let t = g.r.report("checks", 0, i64::MAX).unwrap();
    assert_eq!(t.rows.len(), 1, "only the unchecked seat");
    let missing = t.rows[0][5].as_str().unwrap();
    assert_eq!(missing.split(' ').count(), 5, "{missing}");
    assert!(missing.contains("waiver") && missing.contains("pickup"));
    let t = g.r.report("waivers", 0, i64::MAX).unwrap();
    assert_eq!(&t.rows[0][2..], &[json!(2), json!(1), json!(1)]);
    assert!(g.r.report("nope", 0, i64::MAX).is_err());
    let t = g.r.report("runs", NOW + 30 * DAY, i64::MAX).unwrap();
    assert!(t.rows.is_empty(), "outside the window");
}

#[test]
fn no_shows_waitlist_and_credits_report() {
    let (g, run, a) = setup();
    let full = serde_json::from_str(r#"{"seats": 2}"#).unwrap();
    g.r.edit_run(&run, &full).unwrap();
    g.r.join_waitlist(&run, "bea", "bea-kid1").unwrap();
    g.set(NOW + 6 * DAY);
    g.r.no_show(&a, "staff1").unwrap();
    let t = g.r.report("noshows", 0, i64::MAX).unwrap();
    assert_eq!((t.rows.len(), t.rows[0][0].clone()), (1, json!(a)));
    let t = g.r.report("waitlist", 0, i64::MAX).unwrap();
    assert_eq!(t.rows[0][2], json!(1));
    let t = g.r.report("credits", 0, i64::MAX).unwrap();
    let lines: Vec<&str> = t.rows.iter().map(|r| r[0].as_str().unwrap()).collect();
    assert_eq!(
        lines,
        ["issued", "voided", "used", "expiring_30d", "expired_unused"]
    );
}

#[tokio::test]
async fn csv_exports_are_staff_only_defused_and_hold_no_sealed_field() {
    use axum::body::Body;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let (g, _, _) = setup();
    let app = g.app();
    let (c, v) = web::call(&app, "GET", "/api/admin/reports", "admin", "").await;
    assert_eq!(c.as_u16(), 200, "{v}");
    let kinds: Vec<String> = v["data"]["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_str().unwrap().into())
        .collect();
    assert_eq!(kinds.len(), 9);
    let mut all = String::new();
    for k in &kinds {
        let req = axum::http::Request::get(format!("/api/admin/reports/{k}.csv"))
            .header("x-test-user", "admin");
        let res = app
            .clone()
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status().as_u16(), 200, "{k}");
        assert!(res.headers()["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/csv"));
        let b = res.into_body().collect().await.unwrap().to_bytes();
        all += std::str::from_utf8(&b).unwrap();
    }
    assert!(all.contains("\"'=HYPERLINK(1)\""), "formula defused: {all}");
    assert!(!all.contains(",\"=HYPERLINK"));
    let low = all.to_lowercase();
    for w in ["medical", "allerg", "dietary", "sealed", "at pickup"] {
        assert!(!low.contains(w), "{w} leaked into an export");
    }
    let (c, _) = web::call(&app, "GET", "/api/admin/reports/runs", "ana", "").await;
    assert_eq!(c.as_u16(), 403, "members cannot read reports");
    let (c, v): (_, Value) =
        web::call(&app, "GET", "/api/admin/reports/nope.csv", "admin", "").await;
    assert_eq!(c.as_u16(), 404, "{v}");
}
