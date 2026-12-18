//! `lilith_mcp::Audit` over the kernel's hash-chained audit log.

use lilith_mcp::{Audit, Entry};
use lilith_store::{Conn, Store};

use crate::audit::{row_hash, Event, Row, GENESIS};

/// Audit action of every MCP tool call.
pub const ACTION: &str = "mcp.call";

/// Appends one `mcp.call` row per call. The entry carries no arguments and no token
/// secret; the tool name is the caller's text, so it is cut to the registry alphabet.
/// A committed call's row is appended on the call's own transaction (`record_on`).
#[derive(Debug, Clone)]
pub struct KernelAudit(pub Store);

impl Audit for KernelAudit {
    fn record(&self, e: &Entry) -> Result<(), String> {
        self.0.write(|c| row(c, e)).map_err(|e| e.to_string())
    }

    fn record_on(&self, c: &Conn<'_>, e: &Entry) -> Result<(), String> {
        row(c, e).map_err(|e| e.to_string())
    }

    /// SEC-ML M9: the detail of an internal error goes to tracing only.
    fn internal(&self, request: &str, detail: &str) {
        tracing::error!(request, detail, "mcp: internal error");
    }
}

fn row(c: &Conn<'_>, e: &Entry) -> lilith_store::Result<()> {
    let actor = match e.token {
        Some(id) => format!("agent:{id}"),
        None => "agent:unverified".to_string(),
    };
    let target = format!("tool:{}", tool_name(&e.tool));
    // Every value is from a fixed alphabet (perm names, outcomes, hex, UUIDs).
    let q = |v: Option<&str>| v.map_or("null".to_string(), |v| format!("\"{v}\""));
    let data = format!(
        "{{\"scope\":{},\"dry_run\":{},\"outcome\":\"{}\",\"request\":{},\"ip\":{}}}",
        q(e.scope.map(|s| s.perm())),
        e.dry_run,
        e.outcome,
        q(e.request.as_deref()),
        q(e.ip.as_deref()),
    );
    #[rustfmt::skip]
    let ev = Event { actor: &actor, action: ACTION, target: &target, data: &data };
    append_on(c, ev)
}

/// Append `ev` at the head of the chain on `c`, the caller's open write transaction
/// (same row shape and hash as `audit::append`, which opens its own).
pub(super) fn append_on(c: &Conn<'_>, ev: Event<'_>) -> lilith_store::Result<()> {
    let sql = "SELECT seq, hash FROM audit_log ORDER BY seq DESC LIMIT 1";
    let head: Option<(i64, String)> = c.opt(sql, [])?;
    let (last, prev_hash) = head.unwrap_or_else(|| (0, GENESIS.to_string()));
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    #[rustfmt::skip]
    let mut r = Row { seq: last + 1, ts, actor: ev.actor.into(), action: ev.action.into(), target: ev.target.into(), data: ev.data.into(), prev_hash, hash: String::new() };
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

/// At most 64 characters of `[a-z0-9._-]`; anything else becomes `?`.
fn tool_name(raw: &str) -> String {
    raw.chars()
        .take(64)
        .map(|c| match c {
            'a'..='z' | '0'..='9' | '.' | '_' | '-' => c,
            _ => '?',
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn tool_names_are_cut_to_the_registry_alphabet() {
        assert_eq!(super::tool_name("notes.add"), "notes.add");
        assert_eq!(super::tool_name("a\"b\n"), "a?b?");
        assert_eq!(super::tool_name(&"x".repeat(500)).len(), 64);
    }
}
