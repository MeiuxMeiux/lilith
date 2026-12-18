//! SMS plugin wiring (W5-11b, feature `sms`, OFF by default): the [`Host`] the routes ask
//! (session + CSRF + step-up, live RBAC and settings, webhook bucket, vault MACs (MSG-03b), the
//! shared ledger: $0 cap refuses every send), inbound texts into intake ([`thread`]), provider
//! per [`creds`] (MSG-02a), panel key status [`status`] (L1-06); numbers are vault-sealed.
use std::sync::Arc;

use axum::extract::Request;
use axum::http::{header, HeaderMap};
use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Sessions, CSRF_HEADER};
use lilith_kernel::config::Loaded;
use lilith_kernel::limits::{Limit, RateLimit};
use lilith_ledger::StoreLedger;
use lilith_plugin_sms::{Budget, Caller, CredStatus, Host, SmsProvider, SmsWeb};
use lilith_sdk::Plugin;
use lilith_store::{AuditSink, PluginStore, Store, Ulid};

use super::Wiring;
#[path = "sms_creds.rs"]
pub mod creds;
pub use creds::Unwired;
#[path = "sms_seal.rs"]
pub mod seal;
#[path = "sms_status.rs"]
pub mod status;
#[path = "sms_thread.rs"]
pub mod thread;

/// Plugin id (permission namespace, settings key, mount `/p/sms`).
pub const ID: &str = "sms";
/// The table prefix the plugin's store is walled to (SECURITY-REVIEW-1 P9).
pub const PREFIX: &str = "sms_";
/// Webhooks per client: a burst of 60, then 2 a second.
pub const HOOK_LIMIT: Limit = Limit {
    burst: 60,
    per_sec: 2.0,
};

/// Host services for the SMS routes over lilithd's sessions, store, vault and ledger.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct SmsHost {
    sessions: Sessions,
    store: Store,
    limit: RateLimit,
    wiring: Wiring,
    ledger: Arc<StoreLedger>,
    base: String,
}

impl Host for SmsHost {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let cookie = head.get(header::COOKIE)?.to_str().ok()?;
        let token = from_cookie_header(cookie)?;
        let s = self.sessions.resolve(&self.store, token).ok()?;
        let csrf = head.get(CSRF_HEADER).and_then(|v| v.to_str().ok());
        Some(Caller {
            id: s.user.to_string(),
            csrf_ok: csrf.is_some_and(|c| ct_eq(c, &csrf_for(token))),
            stepped_up: s.stepped_up(),
        })
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        let Ok(user) = member.parse::<Ulid>() else {
            return false;
        };
        self.store
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }
    fn settings(&self) -> Option<String> {
        let q = "SELECT json FROM plugin_settings_revs WHERE plugin = ?1
                 ORDER BY rev DESC LIMIT 1";
        let row = self.store.read(|c| c.opt::<(String,)>(q, [ID]));
        row.ok().flatten().map(|r| r.0)
    }
    fn throttle(&self, req: &Request) -> Result<(), u64> {
        self.limit.check(req)
    }
    fn hmac_sha256(&self, name: &str, msg: &[u8]) -> Option<[u8; 32]> {
        // Unset, unreadable, not attached or not `sms/...` (the SEC-V3 grant): None, refused.
        // The tag is computed in the vault; the key never reaches the plugin.
        let (_, host) = self.wiring.get().ok()?;
        let sms_only = |n: &str| n.starts_with("sms/");
        host.secrets.0.hmac_sha256_with(name, &sms_only, msg).ok()
    }
    fn hmac_sha1(&self, name: &str, msg: &[u8]) -> Option<[u8; 20]> {
        let (_, host) = self.wiring.get().ok()?; // Twilio's auth token: same grant, refusal
        let sms_only = |n: &str| n.starts_with("sms/");
        host.secrets.0.hmac_sha1_with(name, &sms_only, msg).ok()
    }
    fn on_inbound(&self, m: &lilith_plugin_sms::Inbound) -> Result<(), String> {
        thread::inbound(&self.store, &self.wiring, m)
    }
    fn base(&self) -> String {
        self.base.clone()
    }
    fn provider(&self) -> Arc<dyn SmsProvider> {
        creds::live(self.settings().as_deref(), &self.wiring).unwrap_or_else(|| Arc::new(Unwired))
    }
    fn budget(&self) -> Arc<dyn Budget> {
        Arc::new(StoreLedger::clone(&self.ledger))
    }
    fn sealer(&self) -> Arc<dyn lilith_plugin_sms::Sealer> {
        Arc::new(seal::VaultNumbers(self.wiring.clone()))
    }
    fn credentials(&self) -> CredStatus {
        status::live(self.settings().as_deref(), &self.wiring, &self.ledger)
    }
}

/// Absolute mount URL the provider signs: `https://<domain>/p/sms` when a domain is
/// configured, else `http://<listen>/p/sms` (as the mail admin's mount URL).
pub fn base(loaded: &Loaded, listen: &str) -> String {
    let origin = match &loaded.config.domain {
        Some(d) => format!("https://{}", d.to_ascii_lowercase()),
        None => format!("http://{}", listen.to_ascii_lowercase()),
    };
    format!("{origin}/p/{ID}")
}

/// The store walled to [`PREFIX`] (a valid constant: cannot fail). Admin writes land as one
/// chain event on the change's own tx, detail (masked) as `{"detail": ...}`.
pub fn walled(store: &Store) -> PluginStore {
    let audit: AuditSink = Arc::new(|c, e| {
        let data = serde_json::json!({ "detail": e.data }).to_string();
        crate::audit::append_on(c, &e.actor, &e.action, &e.target, &data)
    });
    PluginStore::new(store.clone(), PREFIX)
        .expect("sms prefix")
        .with_audit(audit)
}

/// The SMS plugin over `store`, every route wired.
pub fn plugin(
    store: &Store,
    sessions: &Sessions,
    wiring: &Wiring,
    ledger: &Arc<StoreLedger>,
    (loaded, listen): (&Loaded, &str),
) -> Arc<dyn Plugin> {
    let limit = crate::wire::anansi::limiter(HOOK_LIMIT);
    let host = SmsHost {
        sessions: sessions.clone(),
        store: store.clone(),
        limit,
        wiring: wiring.clone(),
        ledger: ledger.clone(),
        base: base(loaded, listen),
    };
    Arc::new(SmsWeb::new(walled(store), Arc::new(host)))
}
