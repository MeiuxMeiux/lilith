//! "Test this key": one replayed egress call, ledgered at $0, audited without the value.

use super::tests_rig::{rig, CAP, VALUE};

#[tokio::test]
async fn test_key_hits_egress_replay_once_at_zero_cost() {
    let r = rig();
    let me = r.login(r.owner, true);
    let set = r.call("PUT", "/vault/secrets/nocturne/api", Some(&me), true, VALUE);
    assert_eq!(set.await.status, 200);
    let out = r
        .call("POST", "/vault/test/nocturne/api", Some(&me), true, "")
        .await;
    assert_eq!(out.status, 200, "{}", out.body);
    assert_eq!(
        out.body,
        r#"{"name":"nocturne/api","ok":true,"status":200}"#
    );
    assert!(
        !out.body.contains("Nocturne"),
        "provider body is not echoed"
    );
    let ledger = r.ledger.0.lock().unwrap().clone();
    assert_eq!(
        ledger,
        [(CAP.to_string(), 0, Some(false))],
        "one $0 replayed call"
    );
    let rows = r.audit_rows();
    assert!(rows.last().unwrap().contains("vault.test"), "{rows:?}");
    assert!(rows.iter().all(|row| !row.contains(VALUE)));
}

#[tokio::test]
async fn test_key_needs_a_probe_step_up_and_csrf() {
    let r = rig();
    let me = r.login(r.owner, true);
    r.vault.put("nocturne/other", VALUE.as_bytes()).unwrap();
    let out = r
        .call("POST", "/vault/test/nocturne/other", Some(&me), true, "")
        .await;
    assert_eq!(out.status, 404);
    assert!(out.body.contains("no_probe"));
    let out = r
        .call("POST", "/vault/test/nocturne/api", Some(&me), false, "")
        .await;
    assert_eq!(out.status, 403);
    let plain = r.login(r.owner, false);
    let out = r
        .call("POST", "/vault/test/nocturne/api", Some(&plain), true, "")
        .await;
    assert_eq!(out.status, 401);
    assert!(
        r.ledger.0.lock().unwrap().is_empty(),
        "no call left the process"
    );
}
