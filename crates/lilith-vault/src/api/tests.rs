//! V2-07 acceptance: no route returns a value; gates; audit rows hold no value.

use super::tests_rig::{rig, VALUE};
use super::ROUTES;
use crate::VaultError;

const NAME: &str = "nocturne/api";
const URI: &str = "/vault/secrets/nocturne/api";
const SECOND: &str = "nocturne-second-key-91d2e8b4c6a0";

#[tokio::test]
async fn no_route_returns_a_secret_value() {
    let r = rig();
    let me = r.login(r.owner, true);
    // Order matters only so DELETE (clear) runs last.
    let mut order: Vec<&(&str, &str)> = ROUTES.iter().collect();
    order.sort_by_key(|(m, _)| match *m {
        "PUT" => 0,
        "DELETE" => 2,
        _ => 1,
    });
    for (m, path) in order {
        let uri = path.replace("{*name}", NAME);
        let out = r.call(m, &uri, Some(&me), true, VALUE).await;
        assert!(
            (200..300).contains(&out.status),
            "{m} {path}: {}",
            out.status
        );
        for hay in [&out.body, &out.head] {
            assert!(!hay.contains(VALUE), "{m} {path} leaked the value");
            assert!(!hay.contains(&VALUE[..20]), "{m} {path} leaked a prefix");
        }
    }
    let after = r.call("GET", URI, Some(&me), false, "").await;
    assert!(after.body.contains(r#""cleared":true"#), "{}", after.body);
}

#[tokio::test]
async fn set_requires_step_up_csrf_human_and_permission() {
    let r = rig();
    let plain = r.login(r.owner, false);
    let out = r.call("PUT", URI, Some(&plain), true, VALUE).await;
    assert_eq!(out.status, 401);
    assert!(out.body.contains("step_up_required"));
    assert!(out.head.contains("StepUp max_age=300"), "{}", out.head);

    let me = r.login(r.owner, true);
    let out = r.call("PUT", URI, Some(&me), false, VALUE).await;
    assert_eq!(
        (out.status, out.body.as_str()),
        (403, r#"{"error":"csrf"}"#)
    );

    // An agent credential is refused even alongside a stepped-up human cookie.
    let out = r
        .send("PUT", URI, Some(&me), true, Some("nocturne-agent"), VALUE)
        .await;
    assert_eq!(out.status, 403);
    assert!(out.body.contains("human_session_required"));
    let out = r
        .send("PUT", URI, None, false, Some("nocturne-agent"), VALUE)
        .await;
    assert_eq!(out.status, 403);

    let ed = r.login(r.editor, true);
    let out = r.call("PUT", URI, Some(&ed), true, VALUE).await;
    assert_eq!(
        (out.status, out.body.as_str()),
        (403, r#"{"error":"forbidden"}"#)
    );
    assert_eq!(r.call("PUT", URI, None, false, VALUE).await.status, 401);
    assert!(r.vault.meta(NAME).unwrap().is_none(), "nothing was stored");
    assert!(r.audit_rows().is_empty(), "refusals change nothing");
}

#[tokio::test]
async fn set_replace_clear_are_audited_without_the_value() {
    let r = rig();
    let me = r.login(r.owner, true);
    assert_eq!(r.call("PUT", URI, Some(&me), true, VALUE).await.status, 200);
    assert_eq!(
        r.call("PUT", URI, Some(&me), true, SECOND).await.status,
        200
    );
    assert_eq!(r.call("DELETE", URI, Some(&me), true, "").await.status, 200);
    let rows = r.audit_rows();
    let actions: Vec<&str> = rows.iter().map(|l| l.split(' ').nth(1).unwrap()).collect();
    assert_eq!(actions, ["vault.set", "vault.replace", "vault.clear"]);
    for row in &rows {
        assert!(row.starts_with(&r.owner.to_string()), "{row}");
        assert!(row.contains(NAME), "{row}");
        for v in [VALUE, SECOND] {
            assert!(!row.contains(v) && !row.contains(&v[..20]), "{row}");
        }
    }
}

#[tokio::test]
async fn cleared_secret_is_refused_everywhere() {
    let r = rig();
    let me = r.login(r.owner, true);
    assert_eq!(r.call("PUT", URI, Some(&me), true, VALUE).await.status, 200);
    let h = r.vault.handle(NAME).unwrap();
    let m = r.vault.clear(NAME).unwrap();
    assert_eq!((m.fingerprint.as_str(), m.last4.as_str()), ("", ""));
    assert!(matches!(r.vault.handle(NAME), Err(VaultError::NotFound)));
    let used = r.vault.use_secret(&h, <[u8]>::len);
    assert!(matches!(used, Err(VaultError::NotFound)), "{used:?}");
    let out = r
        .call("POST", "/vault/test/nocturne/api", Some(&me), true, "")
        .await;
    assert_eq!(out.status, 404);
    assert!(matches!(
        r.vault.clear("nocturne/none"),
        Err(VaultError::NotFound)
    ));
    // Setting again revives it.
    assert_eq!(
        r.call("PUT", URI, Some(&me), true, SECOND).await.status,
        200
    );
    assert!(r.vault.handle(NAME).is_ok());
}
