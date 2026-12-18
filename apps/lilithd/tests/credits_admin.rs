//! W5-05b admin grants on the live app: `credits.grant` is read live from RBAC (admin and
//! owner hold it; member and moderator get 403), CSRF is required, no step-up; a grant is
//! 200 with its kernel audit row, and a revoke appends a row and keeps the history.
#![cfg(feature = "credits")]

use crate::rig;

use lilith_auth::rbac;
use lilithd::audit::ChainHook;
use rig::{parse, rig, Rig, Who};
use serde_json::json;

const GRANT: &str = "/p/credits/admin/grant";
const ENT: &str = "/p/credits/admin/entitlements";

fn member(r: &Rig, owner: &Who, name: &str, role: &str) -> Who {
    let st = &r.booted.state;
    let user = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, name, role)
    })
    .unwrap();
    r.who(user)
}

fn count(r: &Rig, q: &str) -> i64 {
    let st = &r.booted.state.store;
    st.read(|c| c.one::<(i64,)>(q, [])).unwrap().0
}

#[tokio::test]
async fn grant_gate_audit_and_revoke_keeps_history() {
    let r = rig();
    let owner = r.owner();
    let ada = member(&r, &owner, "Nocturne Ada", "member");
    let moder = member(&r, &owner, "Nocturne Mod", "moderator");
    let admin = member(&r, &owner, "Nocturne Admin", "admin");
    r.booted.state.plugins.enable("credits").unwrap();
    // Enable adds default role grants: SEC-A1 rotates those sessions; re-mint (see nav_sms).
    let (owner, admin) = (r.who(owner.user), r.who(admin.user));
    let to = ada.user.to_string();
    let body = json!({ "member": to, "units": 25, "reason": "Nocturne beta thanks" }).to_string();

    assert_eq!(r.call("POST", GRANT, None, true, Some(&body)).await.0, 401);
    for who in [&ada, &moder] {
        assert_eq!(
            r.call("POST", GRANT, Some(who), true, Some(&body)).await.0,
            403
        );
    }
    let code = r
        .call("POST", GRANT, Some(&admin), false, Some(&body))
        .await
        .0;
    assert_eq!(code, 403, "CSRF");
    let rows = "SELECT COUNT(*) FROM credits_grants WHERE kind = 'admin'";
    assert_eq!(count(&r, rows), 0);

    let audit = "SELECT COUNT(*) FROM audit_log WHERE action = 'credits.grant'";
    for who in [&admin, &owner] {
        let (code, _, text) = r.call("POST", GRANT, Some(who), true, Some(&body)).await;
        assert_eq!(code, 200, "{text}");
    }
    assert_eq!((count(&r, rows), count(&r, audit)), (2, 2));
    let (_, _, text) = r
        .call("GET", "/p/credits/me", Some(&ada), false, None)
        .await;
    assert_eq!(parse(&text)["balance"], json!(60), "2 x 25 + 10 daily");
    let ghost = json!({ "member": "01JNOCTURNEGHOST0000000000", "units": 1, "reason": "r" });
    let code = r
        .call("POST", GRANT, Some(&admin), true, Some(&ghost.to_string()))
        .await
        .0;
    assert_eq!(code, 404, "unknown member");

    let ent = |a: &str| {
        json!({ "member": to, "feature": "nocturne.hd", "action": a, "reason": "r" }).to_string()
    };
    let code = r
        .call("POST", ENT, Some(&moder), true, Some(&ent("grant")))
        .await
        .0;
    assert_eq!(code, 403);
    for a in ["grant", "revoke"] {
        let (code, _, text) = r.call("POST", ENT, Some(&admin), true, Some(&ent(a))).await;
        assert_eq!(code, 200, "{text}");
    }
    let (_, _, text) = r
        .call("GET", "/p/credits/me", Some(&ada), false, None)
        .await;
    assert_eq!(parse(&text)["entitlements"], json!([]), "revoked");
    let hist = "SELECT COUNT(*) FROM credits_entitlements WHERE feature = 'nocturne.hd'";
    assert_eq!(count(&r, hist), 2, "grant row kept after revoke");
    let ev = "SELECT COUNT(*) FROM audit_log WHERE action LIKE 'credits.entitlement.%'";
    assert_eq!(count(&r, ev), 2);
}
