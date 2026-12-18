//! W5-05b admin routes: 401 signed out, 403 for a member or moderator and without CSRF;
//! an admin grant is 200 with its audit event, and a failing audit stores nothing; bad
//! input is refused. Entitlement routes: tests/web_entitle.rs.

mod web_rig;

use serde_json::json;
use web_rig::{web, ADMIN, ALICE, MOD, NOW};

const GRANT: &str = "/admin/grant";

fn grant(units: u64) -> serde_json::Value {
    json!({ "member": ALICE, "units": units, "reason": "Nocturne launch thanks" })
}

#[tokio::test]
async fn grant_gate_audit_and_atomicity() {
    let w = web();
    let rows = "SELECT COUNT(*) FROM credits_grants WHERE kind = 'admin'";
    assert_eq!(
        w.call("POST", GRANT, None, true, Some(grant(9))).await.0,
        401
    );
    for who in [ALICE, MOD] {
        let code = w
            .call("POST", GRANT, Some(who), true, Some(grant(9)))
            .await
            .0;
        assert_eq!(code, 403, "{who}");
    }
    let code = w
        .call("POST", GRANT, Some(ADMIN), false, Some(grant(9)))
        .await
        .0;
    assert_eq!(code, 403, "CSRF");
    assert_eq!(w.count(rows), 0);

    let (code, v) = w
        .call("POST", GRANT, Some(ADMIN), true, Some(grant(9)))
        .await;
    assert_eq!((code, v), (200, json!({ "ok": true })));
    assert_eq!(w.count(rows), 1);
    let audit = w.fake.audit.lock().unwrap().clone();
    assert_eq!(audit.len(), 1);
    assert_eq!(
        (audit[0].0.as_str(), audit[0].1.as_str()),
        (ADMIN, "credits.grant")
    );
    assert_eq!(audit[0].2, ALICE);
    let (_, me) = w.call("GET", "/me", Some(ALICE), false, None).await;
    assert_eq!(me["balance"], json!(14), "9 granted + 5 daily");

    *w.fake.audit_fails.lock().unwrap() = true;
    let code = w
        .call("POST", GRANT, Some(ADMIN), true, Some(grant(9)))
        .await
        .0;
    assert_eq!(code, 500);
    assert_eq!(w.count(rows), 1, "no grant without its audit row");
}

#[tokio::test]
async fn grant_refuses_bad_input() {
    let w = web();
    let bad = [
        (
            json!({ "member": "nocturne-ghost", "units": 1, "reason": "r" }),
            404,
        ),
        (json!({ "member": ALICE, "units": 0, "reason": "r" }), 422),
        (
            json!({ "member": ALICE, "units": 2_000_000, "reason": "r" }),
            422,
        ),
        (json!({ "member": ALICE, "units": 1, "reason": "  " }), 422),
        (
            json!({ "member": ALICE, "units": 1, "reason": "r", "expires_at": NOW }),
            422,
        ),
        (
            json!({ "member": ALICE, "units": 1, "reason": "r", "cap": 9 }),
            400,
        ),
        (json!({ "member": ALICE, "units": -1, "reason": "r" }), 400),
    ];
    for (body, want) in bad {
        let code = w
            .call("POST", GRANT, Some(ADMIN), true, Some(body.clone()))
            .await
            .0;
        assert_eq!(code, want, "{body}");
    }
    assert_eq!(w.count("SELECT COUNT(*) FROM credits_grants"), 0);
    assert!(w.fake.audit.lock().unwrap().is_empty());
    let later = json!({ "member": ALICE, "units": 1, "reason": "r", "expires_at": NOW + 1 });
    assert_eq!(
        w.call("POST", GRANT, Some(ADMIN), true, Some(later))
            .await
            .0,
        200
    );
}
