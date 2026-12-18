//! The ticket book over a walled store handle (SECURITY-REVIEW-1 P9): the host fixes the
//! `tickets_` prefix and installs the kernel audit chain as the handle's sink. A filing
//! stages one `tickets.file` event; the sink writes its chain rows (SEC-T11) on the
//! filing's own connection. The plugin never holds the raw [`Store`].

use std::sync::Arc;

use lilith_plugin_tickets::web::audit::chain_rows;
use lilith_plugin_tickets::Book;
use lilith_store::{AuditSink, PluginStore, Store};

/// Tickets' table prefix (its plugin id plus `_`).
pub const PREFIX: &str = "tickets_";

/// The audit sink: `tickets.create`, then one `tickets.attach` per shot.
fn audit() -> AuditSink {
    Arc::new(|c, e| {
        for r in chain_rows(e) {
            crate::audit::append_on(c, &r.actor, &r.action, &r.target, &r.data)?;
        }
        Ok(())
    })
}

/// The book over `store` for `origin`: walled to [`PREFIX`], audited to the chain.
pub fn book(store: &Store, origin: &str) -> Result<Book, String> {
    let h = PluginStore::new(store.clone(), PREFIX).map_err(|e| e.to_string())?;
    let clock = Arc::new(crate::wire::now_ms);
    Book::new(h.with_audit(audit()), clock, origin).map_err(|e| e.to_string())
}
