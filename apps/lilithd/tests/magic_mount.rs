//! DD-16 mount: the magic-link routes are live on the app, the table is migrated at boot,
//! every request answers the same neutral 202, a junk link is 401 `bad_link`, and (with
//! runs) the staff roles are seeded at boot once an owner exists.
//! Nothing outbound: no member owns the address, so no link is minted or queued.

use crate::rig;

use axum::body::Body;
use axum::http::Request;
use lilith_auth::magic::NEUTRAL;

async fn post(r: &rig::Rig, url: &str, body: &str) -> (u16, serde_json::Value) {
    let req = Request::builder()
        .method("POST")
        .uri(url)
        .header("content-type", "application/json");
    let (code, _, text) = r
        .send(req.body(Body::from(body.to_string())).unwrap())
        .await;
    (code, rig::parse(&text))
}

#[tokio::test]
async fn request_is_neutral_and_junk_redeem_is_refused() {
    let r = rig::rig();
    let body = r#"{"email":"nobody@nocturne.test"}"#;
    let (code, v) = post(&r, "/admin/api/auth/magic", body).await;
    assert_eq!(code, 202, "{v}");
    assert_eq!(v["message"], NEUTRAL);
    let rows: i64 = r
        .booted
        .state
        .store
        .read(|c| c.one("SELECT COUNT(*) FROM magic_links", []))
        .map(|x: (i64,)| x.0)
        .unwrap();
    assert_eq!(rows, 1, "one row per request, known address or not");
    let junk = r#"{"token":"nocturne-not-a-link"}"#;
    let (code, v) = post(&r, "/admin/api/auth/magic/redeem", junk).await;
    assert_eq!(code, 401, "{v}");
    assert_eq!(v["error"], "bad_link");
}

#[tokio::test]
async fn address_limit_answers_429() {
    let r = rig::rig();
    let body = r#"{"email":"limit@nocturne.test"}"#;
    for _ in 0..3 {
        assert_eq!(post(&r, "/admin/api/auth/magic", body).await.0, 202);
    }
    let (code, v) = post(&r, "/admin/api/auth/magic", body).await;
    assert_eq!(code, 429, "{v}");
}

#[cfg(feature = "runs")]
#[test]
fn staff_roles_are_seeded_at_boot_once_an_owner_exists() {
    let roles = |r: &rig::Rig| -> Vec<String> {
        let st = &r.booted.state.store;
        let all = lilith_auth::rbac::in_tx(st, lilith_auth::rbac::roles).unwrap();
        all.into_iter().map(|x| x.0).collect()
    };
    let r = rig::rig();
    assert!(!roles(&r).contains(&"helper".to_string()), "no owner yet");
    let _owner = r.owner();
    r.enable_all();
    let r = rig::reboot(r.dir);
    let got = roles(&r);
    for want in ["dispatcher", "supervisor", "helper"] {
        assert!(got.contains(&want.to_string()), "{want} missing: {got:?}");
    }
    let r = rig::reboot(r.dir); // idempotent
    assert_eq!(roles(&r).len(), got.len());
}
