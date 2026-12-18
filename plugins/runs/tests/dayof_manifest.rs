//! Manifest by role over the day-of routes (DD-08 / DD-09 contract): helper = names +
//! headcount; supervisor = + paid, unmet checks, allergy flags, pickups, contacts; never
//! medical. Unassigned = 403; helper may count but not check. Legs editable without code.

#[path = "dayof_fix.rs"]
mod fix;

use std::sync::Arc;

use fix::web::{call, Fake};
use fix::*;
use lilith_plugin_runs::legs::{LegEdit, Shape};
use lilith_plugin_runs::web_day::day_router;
use serde_json::Value;

fn app(g: &Rig) -> axum::Router {
    day_router(g.r.clone(), Arc::new(Fake), Arc::new(Desk))
}

fn keys(v: &Value) -> Vec<String> {
    let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
    k.sort();
    k
}

#[tokio::test]
async fn helper_sees_names_and_headcount_only() {
    let g = rig();
    let run = run_of(&g, 240);
    seat(&g, &run, "ana-kid1");
    let a = app(&g);
    let m = format!("/api/day/runs/{run}/manifest");
    let (c, v) = call(&a, "GET", &m, "hal", "").await;
    assert_eq!(c, 200, "{v}");
    let m = &v["data"];
    assert_eq!(m["role"], "helper");
    assert_eq!(m["run"]["title"], "Nocturne Sunday");
    assert_eq!(keys(&m["kids"][0]), ["checks", "id", "name"]);
    assert_eq!(m["legs"][0]["expected"], 1);
    let s = v.to_string();
    assert!(!s.contains("peanut") && !s.contains("555-0100") && !s.contains("medical"));
}

#[tokio::test]
async fn supervisor_sees_flags_and_contacts_but_never_medical() {
    let g = rig();
    let run = run_of(&g, 240);
    seat(&g, &run, "ana-kid1");
    let a = app(&g);
    let body = r#"{"dependent":"ana-kid1","leg":"depart","dir":"in","key":"k1","client":"ph"}"#;
    let chk = format!("/api/day/runs/{run}/checks");
    assert_eq!(call(&a, "POST", &chk, "sam", body).await.0, 200);
    let m = format!("/api/day/runs/{run}/manifest");
    let (_, v) = call(&a, "GET", &m, "sam", "").await;
    let k = &v["data"]["kids"][0];
    assert_eq!(v["data"]["role"], "supervisor");
    assert_eq!(k["allergy"][0], "peanut");
    assert_eq!(k["contacts"][0]["phone"], "555-0100");
    assert_eq!(k["pickups"].as_array().unwrap().len(), 2);
    assert_eq!(k["paid"], "unpaid");
    assert_eq!(k["checks"]["depart"], "in");
    assert!(
        !k["unmet"].as_array().unwrap().is_empty(),
        "board checks not ticked"
    );
    assert!(!v.to_string().contains("medical"));
    let (_, v) = call(&a, "GET", "/api/day/runs?date=2026-12-13", "sam", "").await;
    assert_eq!(v["data"]["runs"][0]["id"], run.as_str());
}

#[tokio::test]
async fn roles_gate_the_writes() {
    let g = rig();
    let run = run_of(&g, 240);
    seat(&g, &run, "ana-kid1");
    let a = app(&g);
    let m = format!("/api/day/runs/{run}/manifest");
    assert_eq!(call(&a, "GET", &m, "ana", "").await.0, 403, "not assigned");
    assert_eq!(call(&a, "GET", &m, "", "").await.0, 401);
    let body = r#"{"dependent":"ana-kid1","leg":"depart","dir":"in","key":"k1","client":"ph"}"#;
    let chk = format!("/api/day/runs/{run}/checks");
    assert_eq!(call(&a, "POST", &chk, "hal", body).await.0, 403, "helper");
    let cnt = format!("/api/day/runs/{run}/legs/depart/count");
    let cb = r#"{"counted":1,"key":"c1","client":"ph"}"#;
    let (c, v) = call(&a, "POST", &cnt, "hal", cb).await;
    assert_eq!((c.as_u16(), v["replay"].clone()), (200, false.into()));
    let (c, v) = call(&a, "POST", &cnt, "hal", cb).await;
    assert_eq!((c.as_u16(), v["replay"].clone()), (200, true.into()));
    let out = format!("/api/day/runs/{run}/checkout");
    let b = r#"{"dependent":"ana-kid1","leg":"return","pickup":"p1","code":"9","key":"o","client":"ph"}"#;
    let (c, v) = call(&a, "POST", &out, "sam", b).await;
    assert_eq!((c.as_u16(), v["error"].clone()), (422, "code".into()));
    let b = b.replace("\"9\"", "\"spam\"");
    assert_eq!(call(&a, "POST", &out, "sam", &b).await.0, 429);
}

#[tokio::test]
async fn assigned_crew_without_the_permission_is_refused() {
    let g = rig();
    let run = run_of(&g, 240);
    seat(&g, &run, "ana-kid1");
    let a = app(&g);
    let m = format!("/api/day/runs/{run}/manifest");
    assert_eq!(
        call(&a, "GET", &m, "sam", "").await.0,
        200,
        "with runs.day.view"
    );
    let (c, v) = call(&a, "GET", &m, "rex", "").await;
    assert_eq!((c.as_u16(), v["error"].clone()), (403, "forbidden".into()));
    assert!(!v.to_string().contains("555-0100"));
    let list = "/api/day/runs?date=2026-12-13";
    assert_eq!(call(&a, "GET", list, "rex", "").await.0, 403, "day list");
    let body = r#"{"dependent":"ana-kid1","leg":"depart","dir":"in","key":"k9","client":"ph"}"#;
    let chk = format!("/api/day/runs/{run}/checks");
    assert_eq!(call(&a, "POST", &chk, "rex", body).await.0, 403, "check-in");
}

#[test]
fn legs_are_editable_without_code() {
    let g = rig();
    let run = run_of(&g, 240);
    let shape = vec![
        Shape {
            id: "board".into(),
            label: "Board".into(),
            pct: 0,
        },
        Shape {
            id: "home".into(),
            label: "Home".into(),
            pct: 100,
        },
    ];
    g.r.set_leg_shape(&shape).unwrap();
    assert_eq!(g.r.legs(&run).unwrap().len(), 2);
    let r = g.r.run(&run).unwrap();
    let e = LegEdit {
        label: Some("Lunch stop".into()),
        at: Some(r.starts_ms + 3_600_000),
        expected: Some(2),
    };
    let legs = g.r.edit_leg(&run, "lunch", &e, "admin").unwrap();
    assert_eq!(
        legs.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(),
        ["board", "lunch", "home"]
    );
    assert_eq!(legs[1].expected, 2);
    assert!(g.r.set_leg_shape(&[]).is_err());
}
