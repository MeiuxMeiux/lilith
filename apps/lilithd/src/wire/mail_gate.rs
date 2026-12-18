//! Host authorization for the mail admin API (W1-06c): the [`HostGate`] resolves the
//! lilith-auth session from the request cookie, checks RBAC live in the database, and
//! reads the `mail:broadcast` cap and spend from the ledger (notes/mail.md M8-05a).
//!
//! Agent tokens carry no mail scope: the lilith-auth `Scope` enum has no mail area, so an
//! admin cannot mint a token that holds `mail.*`. A bearer-only caller is therefore
//! `Nobody` and the mail admin is users-only until a mail scope exists. This is the one
//! deviation from notes/mail.md:14, which anticipated agent tokens.

use std::sync::Arc;

use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Sessions};
use lilith_ledger::{Period, StoreLedger};
use lilith_plugin_mail::admin::{Budget, Gate, Head, Who};
use lilith_plugin_mail::send::CAP_BROADCAST;
use lilith_store::Store;

/// The mail admin [`Gate`] over lilithd's session service, store (RBAC) and ledger.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct HostGate {
    sessions: Sessions,
    store: Store,
    ledger: Arc<StoreLedger>,
}

impl HostGate {
    pub fn new(sessions: Sessions, store: Store, ledger: Arc<StoreLedger>) -> Self {
        Self {
            sessions,
            store,
            ledger,
        }
    }
}

impl Gate for HostGate {
    /// Resolve the session cookie live. No cookie, no token, or a dead session is `Nobody`.
    fn who(&self, head: &Head) -> Who {
        let Some(token) = head.cookie.as_deref().and_then(from_cookie_header) else {
            return Who::Nobody;
        };
        match self.sessions.resolve(&self.store, token) {
            Ok(s) => Who::User {
                id: s.user.to_string(),
                csrf_ok: head
                    .csrf
                    .as_deref()
                    .is_some_and(|c| ct_eq(c, &csrf_for(token))),
                stepped_up: s.stepped_up(),
            },
            Err(_) => Who::Nobody,
        }
    }

    /// Live RBAC check (never a token): agents hold no mail scope, so only a user can pass.
    fn can(&self, who: &Who, perm: &str) -> bool {
        let Who::User { id, .. } = who else {
            return false;
        };
        let Ok(user) = id.parse() else {
            return false;
        };
        self.store
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }

    /// The current `mail:broadcast` month cap and spend, in micro-dollars (read-only).
    fn budget(&self) -> Budget {
        let cap = self
            .ledger
            .cap(CAP_BROADCAST, Period::Month)
            .unwrap_or(Some(0))
            .unwrap_or(0);
        let spent = self.ledger.spent(CAP_BROADCAST, Period::Month).unwrap_or(0);
        Budget { cap, spent }
    }
}
