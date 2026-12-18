//! Guardians see and change only their own rows; lists carry flags only; every profile
//! view or change writes an access-log row.

mod common;

use common::web::call;
use common::{rig, NOTES};
use serde_json::json;

fn kid() -> Vec<u8> {
    json!({"display_name": "Wren Nocturne", "birth_year": 2016, "has_allergy": true,
           "dietary": ["vegetarian", "nut-free"]})
    .to_string()
    .into_bytes()
}

#[tokio::test]
async fn a_guardian_sees_only_their_own_household() {
    let r = rig();
    let app = r.app();
    let (s, v) = call(&app, "POST", "/api/dependents", "ada", &kid()).await;
    assert_eq!(s, 200, "{v}");
    let id = v["id"].as_str().unwrap().to_string();
    let c = json!({"name": "Mo Nocturne", "phone": "+1 (555) 010-2030", "relation": "aunt"});
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/contacts",
            "ada",
            c.to_string().as_bytes()
        )
        .await
        .0,
        200
    );

    let (_, mine) = call(&app, "GET", "/api/me", "ada", b"").await;
    assert_eq!(mine["dependents"][0]["id"], id);
    assert_eq!(
        mine["dependents"][0]["dietary"],
        json!(["vegetarian", "nut-free"])
    );
    assert_eq!(mine["contacts"].as_array().unwrap().len(), 1);
    let (_, theirs) = call(&app, "GET", "/api/me", "bo", b"").await;
    assert_eq!(theirs["dependents"], json!([]));
    assert_eq!(theirs["contacts"], json!([]));

    let notes = json!({"notes": NOTES}).to_string();
    let uri = format!("/api/dependents/{id}/notes");
    let (s, v) = call(&app, "PUT", &uri, "bo", notes.as_bytes()).await;
    assert_eq!(
        (s.as_u16(), v["error"].as_str()),
        (403, Some("not_guardian"))
    );
    let cid = mine["contacts"][0]["id"].as_str().unwrap();
    let (s, _) = call(&app, "DELETE", &format!("/api/contacts/{cid}"), "bo", b"").await;
    assert_eq!(s, 403);
    let (s, v) = call(&app, "GET", "/api/me", "", b"").await;
    assert_eq!((s.as_u16(), v["error"].as_str()), (401, Some("sign_in")));
    assert_eq!(call(&app, "GET", "/api/me", "ghost", b"").await.0, 403);
}

#[tokio::test]
async fn lists_show_flags_never_sealed_detail() {
    let r = rig();
    let app = r.app();
    let (_, v) = call(&app, "POST", "/api/dependents", "ada", &kid()).await;
    let id = v["id"].as_str().unwrap();
    let notes = json!({"notes": NOTES}).to_string();
    let (s, _) = call(
        &app,
        "PUT",
        &format!("/api/dependents/{id}/notes"),
        "ada",
        notes.as_bytes(),
    )
    .await;
    assert_eq!(s, 200);
    let (_, me) = call(&app, "GET", "/api/me", "ada", b"").await;
    assert_eq!(me["dependents"][0]["has_notes"], true);
    assert_eq!(me["dependents"][0]["has_allergy"], true);
    assert!(!me.to_string().contains("epipen"), "{me}");
    let (_, list) = call(&app, "GET", "/api/admin/households", "staff", b"").await;
    assert_eq!(list["rows"][0]["guardian"], "ada Nocturne");
    assert_eq!(list["rows"][0]["kids"][0]["has_notes"], true);
    assert_eq!(list["rows"][0]["contacts"], 0);
    assert!(!list.to_string().contains("epipen"), "{list}");
    assert_eq!(
        call(&app, "GET", "/api/admin/households", "ada", b"")
            .await
            .0,
        403
    );
    let (_, hit) = call(&app, "GET", "/api/admin/households?q=wren", "staff", b"").await;
    assert_eq!(hit["rows"].as_array().unwrap().len(), 1);
    let (_, miss) = call(&app, "GET", "/api/admin/households?q=zed", "staff", b"").await;
    assert_eq!(miss["rows"], json!([]));
}

#[tokio::test]
async fn every_profile_view_and_change_is_logged() {
    let r = rig();
    let app = r.app();
    let (_, v) = call(&app, "POST", "/api/dependents", "ada", &kid()).await;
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
    let p = json!({"name": "Mo Nocturne", "relation": "aunt"}).to_string();
    call(&app, "POST", "/api/pickups", "ada", p.as_bytes()).await;
    call(&app, "GET", "/api/me", "ada", b"").await;
    call(&app, "GET", "/api/admin/households", "staff", b"").await;
    let got: Vec<(String, String, String)> = r
        .log()
        .into_iter()
        .map(|(a, _, act, k, _)| (a, act, k))
        .collect();
    let want = [
        ("ada", "dependent.add", "change"),
        ("ada", "notes.set", "change"),
        ("ada", "pickup.add", "change"),
        ("ada", "household.view", "view"),
        ("staff", "household.list", "view"),
    ];
    let want: Vec<(String, String, String)> = want
        .iter()
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
        .collect();
    assert_eq!(got, want);
    r.h.log(
        "staff",
        &id,
        "note.add",
        lilith_plugin_household::Kind::Change,
        "",
    )
    .unwrap();
    assert_eq!(r.log().last().unwrap().2, "note.add");
}
