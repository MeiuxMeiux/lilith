//! Write-only vault API (card V2-07): set, replace, clear and test a secret by name.
//!
//! - Every response carries metadata only: name, fingerprint, last4, key version.
//!   No route reads a value back; the inventory test walks every route's body.
//! - Changes need a [`Human`] (an A2-04 cookie session stepped up within 5 minutes;
//!   any `Authorization` credential, i.e. an agent token, is 403 by construction),
//!   a CSRF token ([`CsrfGuard`](lilith_auth::session::http::CsrfGuard)) and the live
//!   RBAC permission [`PERM`].
//! - Every set, replace, clear and test is appended to the K1-07 audit chain with the
//!   fingerprint only, never the value. Set/replace/clear rows commit in the same
//!   write as the change ([`AuditOn`]); tests go through the [`AuditSink`].
//! - "Test this key" runs the secret's [`Probe`]: one cheap provider call through
//!   `lilith-egress` (its capability policy and ledger apply).
//!
//! Mount with the A2-04 session layer on top:
//! `router(api).layer(from_fn_with_state(session_state, session::http::layer))`.

mod gate;
mod handlers;
mod probe;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_call;
#[cfg(test)]
mod tests_probe;
#[cfg(test)]
mod tests_rig;
#[cfg(test)]
mod tests_write;
mod write;

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use axum::Router;
use lilith_egress::Egress;
use lilith_sdk::caps::AuditSink;
use lilith_store::Conn;

use crate::{Vault, MAX_SECRET};

pub use gate::Human;
pub use probe::Probe;

/// RBAC permission for every vault route (owner and admin hold it by default).
pub const PERM: &str = "settings.edit";

/// Every route: (method, path). The inventory test exercises each one.
pub const ROUTES: &[(&str, &str)] = &[
    ("GET", "/vault/secrets"),
    ("GET", "/vault/secrets/{*name}"),
    ("PUT", "/vault/secrets/{*name}"),
    ("DELETE", "/vault/secrets/{*name}"),
    ("POST", "/vault/test/{*name}"),
];

/// Appends one audit row on the caller's open write transaction (actor, action, target,
/// data). lilithd passes its K1-07 `audit::append_on`; set/replace/clear call it inside
/// the vault's write so the change and its row commit together (V4).
pub type AuditOn = fn(&Conn<'_>, &str, &str, &str, &str) -> lilith_store::Result<()>;

/// Route state: the vault, the audit sink (probe rows) and the in-write audit hook
/// (set/replace/clear rows), egress, and one probe per secret name.
#[derive(Clone)]
pub struct VaultApi {
    pub vault: Arc<Vault>,
    pub audit: Arc<dyn AuditSink>,
    pub audit_on: AuditOn,
    pub egress: Arc<Egress>,
    pub probes: Arc<HashMap<String, Arc<dyn Probe>>>,
}

impl fmt::Debug for VaultApi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut names: Vec<&String> = self.probes.keys().collect();
        names.sort();
        f.debug_struct("VaultApi")
            .field("probes", &names)
            .finish_non_exhaustive()
    }
}

/// The vault routes (see [`ROUTES`]). Bodies above [`MAX_SECRET`] are refused (413).
pub fn router(api: VaultApi) -> Router {
    Router::new()
        .route("/vault/secrets", get(handlers::list))
        .route(
            "/vault/secrets/{*name}",
            get(handlers::meta)
                .put(handlers::set)
                .delete(handlers::clear),
        )
        .route("/vault/test/{*name}", post(probe::test_key))
        .layer(DefaultBodyLimit::max(MAX_SECRET))
        .with_state(api)
}

/// JSON string escaping for the hand-rendered bodies (the crate has no serializer).
pub(crate) fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if u32::from(c) < 0x20 => o.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => o.push(c),
        }
    }
    o
}
