//! A seeded Nocturne household round-trips: the portal contract in, the guardian's JSON
//! export out (their own notes included, logged), and a delete request recorded.

mod common;

use common::web::call;
use common::{rig, NOTES};
use serde_json::json;

#[tokio::test]
async fn a_nocturne_household_round_trips_through_export() {
    let r = rig();
    let app = r.app();
    let kid = json!({"display_name": "Wren Nocturne", "birth_year": 2016, "has_allergy": true,
        "dietary": ["halal"]})
    .to_string();
    let (_, v) = call(&app, "POST", "/api/dependents", "ada", kid.as_bytes()).await;
    let id = v["id"].as_str().unwrap().to_string();
    let notes = json!({"notes": NOTES}).to_string();
    call(
        &app,
        "PUT",
        &format!("/api/dependents/{id}/notes"),
        "ada",
        notes.as_bytes(),
    )
    .await;
    let c = json!({"name": "Mo Nocturne", "phone": "555 010 2030", "relation": "aunt"}).to_string();
    call(&app, "POST", "/api/contacts", "ada", c.as_bytes()).await;
    let bad = json!({"name": "Mo", "phone": "call me", "relation": "aunt"}).to_string();
    let (s, v) = call(&app, "POST", "/api/contacts", "ada", bad.as_bytes()).await;
    assert_eq!((s.as_u16(), v["error"].as_str()), (422, Some("invalid")));
    let p = json!({"name": "Mo Nocturne", "relation": "aunt"}).to_string();
    let (_, pk) = call(&app, "POST", "/api/pickups", "ada", p.as_bytes()).await;
    assert!(pk["code"].as_str().is_some_and(|c| c.len() == 10));

    let (s, out) = call(&app, "GET", "/api/export", "ada", b"").await;
    assert_eq!(s, 200, "{out}");
    assert_eq!(out["guardian"], "ada");
    assert_eq!(out["dependents"][0]["display_name"], "Wren Nocturne");
    assert_eq!(out["dependents"][0]["dietary"], json!(["halal"]));
    assert_eq!(out["notes"][&id], NOTES);
    assert_eq!(out["contacts"][0]["phone"], "555 010 2030");
    assert_eq!(out["pickups"][0]["name"], "Mo Nocturne");
    assert!(!out.to_string().contains(pk["code"].as_str().unwrap()));
    let (_, other) = call(&app, "GET", "/api/export", "bo", b"").await;
    assert_eq!(other["dependents"], json!([]));
    assert!(r
        .log()
        .iter()
        .any(|l| l.0 == "ada" && l.2 == "household.export"));

    let (s, d) = call(&app, "POST", "/api/delete-request", "ada", b"").await;
    assert_eq!(s, 200, "{d}");
    let (n,): (i64,) = r
        .store
        .read(|c| {
            c.one(
                "SELECT COUNT(*) FROM household_delete_requests WHERE guardian_user = 'ada'",
                [],
            )
        })
        .unwrap();
    assert_eq!(n, 1);
    assert!(r
        .audit
        .lock()
        .unwrap()
        .iter()
        .any(|a| a.1 == "household.delete.request"));
}
