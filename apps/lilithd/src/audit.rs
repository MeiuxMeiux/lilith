//! Auth hooks into the K1-07 audit chain. rbac/setup hooks write on the caller's
//! connection inside its transaction, so this appends there (same row shape and hash
//! as `lilith_kernel::audit::append`, which opens its own write).

use lilith_auth::{app_handoff, devices, rbac, setup};
use lilith_kernel::audit::{row_hash, Row, GENESIS};
use lilith_store::Conn;

/// Append one event at the head of the chain on `c`.
pub fn append_on(
    c: &Conn<'_>,
    actor: &str,
    action: &str,
    target: &str,
    data: &str,
) -> lilith_store::Result<()> {
    let head: Option<(i64, String)> = c.opt(
        "SELECT seq, hash FROM audit_log ORDER BY seq DESC LIMIT 1",
        [],
    )?;
    let (last, prev_hash) = head.unwrap_or_else(|| (0, GENESIS.to_string()));
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    let mut row = Row {
        seq: last + 1,
        ts,
        actor: actor.into(),
        action: action.into(),
        target: target.into(),
        data: data.into(),
        prev_hash,
        hash: String::new(),
    };
    row.hash = row_hash(&row);
    c.execute(
        "INSERT INTO audit_log (seq, ts, actor, action, target, data, prev_hash, hash)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        (
            row.seq,
            row.ts,
            &row.actor,
            &row.action,
            &row.target,
            &row.data,
            &row.prev_hash,
            &row.hash,
        ),
    )?;
    Ok(())
}

/// The hook handed to rbac, setup and device calls. Events are recorded by kind only (their
/// `Debug` never carries tokens), as a JSON string.
#[derive(Debug, Clone, Copy)]
pub struct ChainHook;

fn kind<T: std::fmt::Debug>(ev: &T) -> String {
    let d = format!("{ev:?}");
    d.split(|ch: char| !ch.is_ascii_alphanumeric())
        .next()
        .unwrap_or("event")
        .to_string()
}

impl rbac::AuditHook for ChainHook {
    fn record(&self, c: &Conn<'_>, e: &rbac::Event) -> lilith_store::Result<()> {
        let data = serde_json::json!({ "event": format!("{e:?}") }).to_string();
        append_on(c, "rbac", &format!("rbac.{}", kind(e)), "users", &data)
    }
}

impl setup::AuditHook for ChainHook {
    fn record(&self, c: &Conn<'_>, e: &setup::Event) -> lilith_store::Result<()> {
        let data = serde_json::json!({ "event": format!("{e:?}") }).to_string();
        append_on(c, "setup", &format!("setup.{}", kind(e)), "setup", &data)
    }
}

impl devices::AuditHook for ChainHook {
    fn record(&self, c: &Conn<'_>, e: &devices::Event) -> lilith_store::Result<()> {
        let data = serde_json::json!({ "event": format!("{e:?}") }).to_string();
        append_on(
            c,
            "devices",
            &format!("devices.{}", kind(e)),
            "devices",
            &data,
        )
    }
}

impl app_handoff::AuditHook for ChainHook {
    fn record(&self, c: &Conn<'_>, e: &app_handoff::Event) -> lilith_store::Result<()> {
        let data = serde_json::json!({ "event": format!("{e:?}") }).to_string();
        let action = format!("app_handoff.{}", kind(e));
        append_on(c, "app_handoff", &action, "app_handoffs", &data)
    }
}
