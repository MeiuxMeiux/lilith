//! BETA-SEC-V7: `POST /admin/api/vault/export`. Feature off: 404. Feature on: owner +
//! fresh step-up only (no step-up 401; admin, agent credential 403); the audit row holds
//! the fingerprint only; the downloaded file restores the key on a fresh temp dir.
//! Every key here is generated at runtime inside the rig's temp dir.

use crate::rig;

use rig::{rig, Rig, Who};

const PATH: &str = "/admin/api/vault/export";
// Fictional, runtime-only test passphrase.
const BODY: &str = r#"{"passphrase":"nocturne correct horse battery"}"#;

async fn export(r: &Rig, w: &Who, bearer: bool, body: &str) -> (u16, String, Vec<u8>) {
    use axum::body::Body;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let mut b = axum::http::Request::post(PATH)
        .header("cookie", w.cookie())
        .header("x-csrf-token", &w.issued.csrf)
        .header("content-type", "application/json");
    if bearer {
        b = b.header("authorization", "Bearer lla_nocturne_agent");
    }
    let req = b.body(Body::from(body.to_string())).unwrap();
    let res = r.app.clone().oneshot(req).await.unwrap();
    let code = res.status().as_u16();
    let ct = res
        .headers()
        .get("content-type")
        .map(|v| v.to_str().unwrap().to_string());
    let bytes = res.into_body().collect().await.unwrap().to_bytes().to_vec();
    (code, ct.unwrap_or_default(), bytes)
}

fn exports(r: &Rig) -> Vec<(String, String, String)> {
    let q = "SELECT actor, target, data FROM audit_log WHERE action = 'vault.master.export'";
    r.booted.state.store.read(|c| c.all(q, [])).unwrap()
}

#[cfg(not(feature = "vault-export"))]
#[tokio::test]
async fn feature_off_is_404() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let (code, _, body) = export(&r, &owner, false, BODY).await;
    assert_eq!(code, 404);
    assert!(String::from_utf8_lossy(&body).contains("vault_export_off"));
    assert!(exports(&r).is_empty());
}

#[cfg(feature = "vault-export")]
#[tokio::test]
async fn only_a_stepped_up_owner_exports() {
    use lilith_auth::rbac;
    use lilithd::audit::ChainHook;
    let r = rig();
    let owner = r.owner();
    assert_eq!(export(&r, &owner, false, BODY).await.0, 401, "no step-up");
    let st = &r.booted.state;
    let new = |c: &lilith_store::Conn<'_>| {
        rbac::create_user(c, &ChainHook, owner.user, "Nocturne Admin", "admin")
    };
    let admin = r.step_up(&r.who(rbac::in_tx(&st.store, new).unwrap()));
    assert_eq!(export(&r, &admin, false, BODY).await.0, 403, "admin");
    let up = r.step_up(&owner);
    assert_eq!(export(&r, &up, true, BODY).await.0, 403, "agent credential");
    let weak = r#"{"passphrase":"short"}"#;
    assert_eq!(export(&r, &up, false, weak).await.0, 400, "weak passphrase");
    assert!(exports(&r).is_empty(), "refusals leave no export row");
}

#[cfg(feature = "vault-export")]
#[tokio::test]
async fn export_is_audited_by_fingerprint_and_restores_on_a_fresh_dir() {
    use lilith_vault::MasterKey;
    let r = rig();
    let up = r.step_up(&r.owner());
    let (code, ct, file) = export(&r, &up, false, BODY).await;
    assert_eq!((code, ct.as_str()), (200, "application/octet-stream"));
    assert!(file.starts_with(b"age-encryption.org/v1\n"), "an age file");
    let live = MasterKey::load(&r.booted.state.data).unwrap();
    let fp = live.fingerprint();
    let rows = exports(&r);
    assert_eq!(rows.len(), 1);
    let (actor, target, data) = &rows[0];
    assert_eq!(
        (actor.as_str(), target.as_str()),
        (up.user.to_string().as_str(), "vault.master")
    );
    assert_eq!(
        data,
        &format!(r#"{{"fingerprint":"{fp}"}}"#),
        "fingerprint only"
    );
    let fresh = tempfile::tempdir().unwrap();
    let pass = "nocturne correct horse battery";
    let back = MasterKey::restore(fresh.path(), &file, pass).unwrap();
    assert_eq!(back.fingerprint(), fp, "the exported key is the live key");
}
