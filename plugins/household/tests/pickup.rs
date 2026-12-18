//! Pickup codes: shown once, only a keyed hash stored, verified in constant time against
//! active pickups, rate-limited per staff member; revoke stops a code at once.

mod common;

use common::web::call;
use common::{rig, NOW};
use lilith_plugin_household::code::{MAX_FAILS, WINDOW_MS};
use lilith_plugin_household::kids::NewKid;
use serde_json::json;

fn seed(r: &common::Rig) -> (String, String, String) {
    let k = NewKid {
        display_name: "Wren Nocturne".into(),
        birth_year: 2016,
        has_allergy: false,
        dietary: vec![],
    };
    let kid = r.h.add_kid("ada", &k).unwrap();
    let (pid, code) = r.h.add_pickup("ada", "Mo Nocturne", "aunt").unwrap();
    (kid, pid, code)
}

#[tokio::test]
async fn staff_verify_matches_misses_and_rate_limits() {
    let r = rig();
    let (kid, pid, code) = seed(&r);
    let app = r.app();
    let body = |c: &str| {
        json!({"dependent": kid, "code": c})
            .to_string()
            .into_bytes()
    };
    let spaced = format!("{} {}", &code[..5], code[5..].to_lowercase());
    let (s, v) = call(
        &app,
        "POST",
        "/api/admin/pickups/verify",
        "staff",
        &body(&spaced),
    )
    .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["pickup"]["id"], pid);
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/admin/pickups/verify",
            "ada",
            &body(&code)
        )
        .await
        .0,
        403
    );
    for _ in 0..MAX_FAILS {
        let (s, _) = call(
            &app,
            "POST",
            "/api/admin/pickups/verify",
            "staff",
            &body("WRONG23456"),
        )
        .await;
        assert_eq!(s, 404);
    }
    let (s, v) = call(
        &app,
        "POST",
        "/api/admin/pickups/verify",
        "staff",
        &body(&code),
    )
    .await;
    assert_eq!(
        (s.as_u16(), v["error"].as_str()),
        (429, Some("rate_limited"))
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/admin/pickups/verify",
            "nurse",
            &body(&code)
        )
        .await
        .0,
        200
    );
    r.set(NOW + WINDOW_MS + 1);
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/admin/pickups/verify",
            "staff",
            &body(&code)
        )
        .await
        .0,
        200
    );
    let tries = r
        .log()
        .iter()
        .filter(|l| l.2.starts_with("pickup.verify"))
        .count();
    assert_eq!(tries, 1 + MAX_FAILS as usize + 2);
}

#[tokio::test]
async fn a_revoked_or_foreign_code_does_not_verify() {
    let r = rig();
    let (kid, pid, code) = seed(&r);
    let (_, other) = r.h.add_pickup("bo", "Zed Nocturne", "uncle").unwrap();
    assert!(
        r.h.verify_code("staff", &kid, &other).is_err(),
        "another household's code"
    );
    let app = r.app();
    let (s, _) = call(
        &app,
        "POST",
        &format!("/api/pickups/{pid}/revoke"),
        "bo",
        b"",
    )
    .await;
    assert_eq!(s, 403);
    let (s, _) = call(
        &app,
        "POST",
        &format!("/api/pickups/{pid}/revoke"),
        "ada",
        b"",
    )
    .await;
    assert_eq!(s, 200);
    assert!(r.h.verify_code("staff", &kid, &code).is_err());
    let (_, me) = call(&app, "GET", "/api/me", "ada", b"").await;
    assert_eq!(me["pickups"], json!([]));
}
