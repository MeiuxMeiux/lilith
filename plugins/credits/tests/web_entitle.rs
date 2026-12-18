//! W5-05b entitlement route: 403 for a moderator and without CSRF; grant then revoke
//! appends two rows (history kept), each audited; `/me` lists only live entitlements.

mod web_rig;

use serde_json::json;
use web_rig::{web, ADMIN, ALICE, MOD};

const ENT: &str = "/admin/entitlements";

#[tokio::test]
async fn revoke_keeps_history() {
    let w = web();
    let ent = |action: &str| json!({ "member": ALICE, "feature": "nocturne.hd", "action": action, "reason": "r" });
    assert_eq!(
        w.call("POST", ENT, Some(MOD), true, Some(ent("grant")))
            .await
            .0,
        403
    );
    assert_eq!(
        w.call("POST", ENT, Some(ADMIN), false, Some(ent("grant")))
            .await
            .0,
        403
    );
    assert_eq!(
        w.call("POST", ENT, Some(ADMIN), true, Some(ent("grant")))
            .await
            .0,
        200
    );
    let (_, me) = w.call("GET", "/me", Some(ALICE), false, None).await;
    assert_eq!(me["entitlements"][0]["feature"], json!("nocturne.hd"));

    assert_eq!(
        w.call("POST", ENT, Some(ADMIN), true, Some(ent("revoke")))
            .await
            .0,
        200
    );
    let (_, me) = w.call("GET", "/me", Some(ALICE), false, None).await;
    assert_eq!(me["entitlements"], json!([]));
    let rows = "SELECT COUNT(*) FROM credits_entitlements WHERE feature = 'nocturne.hd'";
    assert_eq!(w.count(rows), 2, "grant row kept after revoke");
    let actions: Vec<String> = w
        .fake
        .audit
        .lock()
        .unwrap()
        .iter()
        .map(|e| e.1.clone())
        .collect();
    assert_eq!(
        actions,
        ["credits.entitlement.grant", "credits.entitlement.revoke"]
    );
    assert_eq!(
        w.call("POST", ENT, Some(ADMIN), true, Some(ent("delete")))
            .await
            .0,
        422
    );
}
