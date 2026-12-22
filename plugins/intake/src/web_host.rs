//! The host port for the routes: who is calling (session + CSRF from the head), live
//! RBAC, the settings read live, the kernel rate limit, the bot check (lilith-anansi) on
//! the public forms, the live price book and the audit chain. The plugin never reads
//! sessions, tokens, prices or the settings table itself.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::HeaderMap;
use lilith_anansi::Verdict;
use lilith_pricing::{Policy, PriceBook};
use lilith_store::Conn;

/// The permission behind every admin route (plugin.toml; admin, owner `*`).
pub const MANAGE_PERM: &str = "intake.manage";

/// The guarded public forms (`GET /form/{kind}` hands out each one's bot-check fields).
pub(crate) const FORMS: [&str; 4] = ["inquiry", "book", "request", "contact"];

/// The signed-in caller, resolved by the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub id: String,
    pub csrf_ok: bool,
}

/// Appends one audit event `(actor, action, target, data)` on the change's own write
/// connection, so the change and its audit row commit together or not at all.
pub type AuditFn =
    Arc<dyn Fn(&Conn<'_>, &str, &str, &str, &str) -> lilith_store::Result<()> + Send + Sync>;

/// Host services for the routes.
pub trait Host: Send + Sync {
    /// The signed-in member, `None` without a live session.
    fn who(&self, head: &HeaderMap) -> Option<Caller>;
    /// Does `member` hold `perm` right now (RBAC read live, never a token)?
    fn can(&self, member: &str, perm: &str) -> bool;
    /// The newest saved settings JSON for the plugin, read on every request.
    fn settings(&self) -> Option<String>;
    /// The kernel token bucket for public routes: `Err(ms)` = 429 + `Retry-After`.
    fn throttle(&self, req: &Request) -> Result<(), u64>;
    /// The bot check over the posted fields: the signed form token (time + single-use
    /// nonce, the public form's CSRF), honeypot, proof of work and score. `head`
    /// carries the client address. A bad or replayed token is `Tarpit`.
    fn bot(&self, head: &Parts, fields: &[(String, String)]) -> Verdict;
    /// Fresh hidden bot-check fields for the form `kind` (`inquiry`, `book`, `request`); empty when
    /// the host guards nothing.
    fn form(&self, kind: &str) -> Vec<(String, String)> {
        let _ = kind;
        Vec::new()
    }
    /// Does `[start, end)` ms overlap the owner's outside busy time (an imported
    /// calendar: start and end only)? Default: nothing outside.
    fn busy(&self, start_ms: i64, end_ms: i64) -> bool {
        let _ = (start_ms, end_ms);
        false
    }
    /// Is the same resource (the one bus) used in `[start, end)` ms by another plugin's
    /// schedule? Read on the caller's write connection `c`. Default: nothing shares it.
    fn shared(&self, c: &lilith_store::Conn<'_>, s: i64, e: i64) -> lilith_store::Result<bool> {
        let _ = (c, s, e);
        Ok(false)
    }
    /// The live price book and discount policy (`None` = pricing not set up).
    fn prices(&self) -> Option<(PriceBook, Policy)>;
    /// Thread a checked contact submission into a mailbox (the named local part, else the
    /// catch-all), the visitor as sender. `Err` = no mailbox wired; the inquiry is kept.
    fn deliver(&self, c: &crate::Contact) -> Result<(), String> {
        let _ = c;
        Err("no mailbox wired".into())
    }
}
