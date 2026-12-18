//! V4: set/replace/clear and the audit row commit in one write. A failing append
//! leaves the secret unchanged and answers 500; the chain stays intact.

use lilith_kernel::audit::{self, row_hash, Row, Verdict, GENESIS};
use lilith_store::Conn;

use super::tests_rig::{rig, rig_with, VALUE};

const NAME: &str = "nocturne/api";
const URI: &str = "/vault/secrets/nocturne/api";
const SECOND: &str = "nocturne-second-key-91d2e8b4c6a0";

/// Test stand-in for lilithd's `audit::append_on` (the vault crate cannot depend on
/// lilithd): the K1-07 row shape and hash on the caller's connection.
pub(super) fn chain_on(
    c: &Conn<'_>,
    actor: &str,
    action: &str,
    target: &str,
    data: &str,
) -> lilith_store::Result<()> {
    let head = c.opt::<(i64, String)>(
        "SELECT seq, hash FROM audit_log ORDER BY seq DESC LIMIT 1",
        [],
    )?;
    let (last, prev_hash) = head.unwrap_or_else(|| (0, GENESIS.to_string()));
    #[rustfmt::skip]
    let mut r = Row { seq: last + 1, ts: 1, actor: actor.into(), action: action.into(), target: target.into(), data: data.into(), prev_hash, hash: String::new() };
    r.hash = row_hash(&r);
    c.execute(
        "INSERT INTO audit_log (seq, ts, actor, action, target, data, prev_hash, hash)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        (
            r.seq,
            r.ts,
            &r.actor,
            &r.action,
            &r.target,
            &r.data,
            &r.prev_hash,
            &r.hash,
        ),
    )?;
    Ok(())
}

fn broken(_: &Conn<'_>, _: &str, _: &str, _: &str, _: &str) -> lilith_store::Result<()> {
    Err(lilith_store::Error::Refused("forced audit failure".into()))
}

#[tokio::test]
async fn audit_failure_on_first_set_leaves_no_secret() {
    let r = rig_with(broken);
    let me = r.login(r.owner, true);
    let out = r.call("PUT", URI, Some(&me), true, VALUE).await;
    assert_eq!(out.status, 500);
    assert!(out.body.contains("audit") && !out.body.contains(VALUE));
    assert!(r.vault.meta(NAME).unwrap().is_none(), "rolled back");
    assert!(r.audit_rows().is_empty());
}

#[tokio::test]
async fn audit_failure_on_replace_and_clear_keeps_the_old_secret() {
    let r = rig_with(broken);
    let before = r.vault.put(NAME, VALUE.as_bytes()).unwrap();
    let me = r.login(r.owner, true);
    assert_eq!(
        r.call("PUT", URI, Some(&me), true, SECOND).await.status,
        500
    );
    assert_eq!(r.call("DELETE", URI, Some(&me), true, "").await.status, 500);
    let now = r.vault.meta(NAME).unwrap().unwrap();
    assert_eq!(now.fingerprint, before.fingerprint, "secret unchanged");
    assert_eq!(now.updated_ms, before.updated_ms);
    assert!(r.vault.handle(NAME).is_ok(), "not cleared");
    assert!(r.audit_rows().is_empty());
}

#[tokio::test]
async fn in_write_rows_keep_the_chain_intact() {
    let r = rig();
    let me = r.login(r.owner, true);
    assert_eq!(r.call("PUT", URI, Some(&me), true, VALUE).await.status, 200);
    audit::append(
        &r.store,
        audit::Event {
            actor: "kernel",
            action: "nocturne.tick",
            target: "-",
            data: "{}",
        },
    )
    .unwrap();
    assert_eq!(
        r.call("PUT", URI, Some(&me), true, SECOND).await.status,
        200
    );
    assert_eq!(r.call("DELETE", URI, Some(&me), true, "").await.status, 200);
    assert_eq!(r.audit_rows().len(), 4);
    assert!(matches!(
        audit::verify(&r.store).unwrap(),
        Verdict::Intact { rows: 4, .. }
    ));
}
