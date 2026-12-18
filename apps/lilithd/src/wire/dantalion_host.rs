//! The Dantalion route host: who is calling (session cookie + `x-csrf-token`), RBAC
//! read live, the newest saved settings JSON (read on every request) and, for the
//! agent feed, a bearer agent token verified for scope `dantalion.ingest`.

use axum::http::{header, HeaderMap};
use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Sessions, CSRF_HEADER};
use lilith_plugin_dantalion::{Caller, Host};
use lilith_store::{Conn, Store, Ulid};
use std::sync::Arc;

use lilith_auth::agent::{self, Agents, Scope};
use lilith_auth::webauthn::SystemClock as AuthClock;

/// The newest saved settings JSON for plugin `id`.
pub fn settings_json(store: &Store, id: &str) -> Option<String> {
    let q = "SELECT json FROM plugin_settings_revs WHERE plugin = ?1 ORDER BY rev DESC LIMIT 1";
    store
        .read(|c| c.opt::<(String,)>(q, [id]))
        .ok()
        .flatten()
        .map(|r| r.0)
}

/// Host services over lilithd's sessions and store.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct DHost {
    sessions: Sessions,
    store: Store,
}

impl DHost {
    pub fn new(sessions: Sessions, store: Store) -> Self {
        Self { sessions, store }
    }
}

impl Host for DHost {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let cookie = head.get(header::COOKIE)?.to_str().ok()?;
        let token = from_cookie_header(cookie)?;
        let s = self.sessions.resolve(&self.store, token).ok()?;
        let csrf = head.get(CSRF_HEADER).and_then(|v| v.to_str().ok());
        Some(Caller {
            id: s.user.to_string(),
            csrf_ok: csrf.is_some_and(|c| ct_eq(c, &csrf_for(token))),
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
        settings_json(&self.store, super::ID)
    }

    /// W7-03: a bearer agent token verified live for `dantalion.ingest` (the minter
    /// must still hold the permission); each use lands on the audit chain.
    fn agent(&self, head: &HeaderMap) -> Option<String> {
        let v = head.get(header::AUTHORIZATION)?.to_str().ok()?;
        let tok = agent::from_auth_header(v)?;
        let agents = Agents::new(Arc::new(AuthClock));
        let p = agents
            .verify(&self.store, &Chain, tok, Scope::DantalionIngest)
            .ok()?;
        Some(p.token.to_string())
    }
}

/// Agent token events on the kernel audit chain (no token material).
struct Chain;

impl agent::AuditHook for Chain {
    fn record(&self, c: &Conn<'_>, e: &agent::Event) -> lilith_store::Result<()> {
        let kind = match e {
            agent::Event::Minted { .. } => "minted",
            agent::Event::Revoked { .. } => "revoked",
            agent::Event::Used { .. } => "used",
        };
        let data = serde_json::json!({ "event": format!("{e:?}") }).to_string();
        crate::audit::append_on(c, "agent", &format!("agent.{kind}"), "agent_tokens", &data)
    }
}
