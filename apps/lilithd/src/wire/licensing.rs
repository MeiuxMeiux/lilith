//! Licensing plugin wiring (W1-13b): the plugin itself stays a plain unit struct; this
//! host wrapper adds the `on_enable` hook that makes (or keeps) the Ed25519 signing key
//! through the plugin's SCOPED context, so the private key is sealed in the vault
//! (`seal:licensing`) the moment licensing is switched on. Idempotent: a re-enable
//! keeps the existing key (`signer::ensure`). L1-04: the admin API (`/p/licensing/admin/*`)
//! over a store handle walled to `licensing_`, audited to the kernel chain, with live
//! sessions, RBAC and step-up.

use std::sync::Arc;

use ::licensing::{lease_for, routes, routes_lease, Error, Keys, Licensing, Terms};
use axum::http::{header, HeaderMap};
use lilith_auth::session::{from_cookie_header, Session, Sessions};
use lilith_sdk::{MigrationSrc, Plugin};
use lilith_store::{AuditSink, PluginStore, Store, Ulid};

use super::Wiring;

/// Plugin id (also its table prefix and permission namespace).
pub const ID: &str = "licensing";

/// Sessions and live RBAC over lilithd's store.
struct Live {
    sessions: Sessions,
    store: Store,
}

impl Live {
    fn session(&self, head: &HeaderMap) -> Option<Session> {
        let token = head
            .get_all(header::COOKIE)
            .iter()
            .find_map(|v| v.to_str().ok().and_then(from_cookie_header))?;
        self.sessions.resolve(&self.store, token).ok()
    }
}

impl routes::Host for Live {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        self.session(head).map(|s| s.user.to_string())
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        let Ok(user) = member.parse::<Ulid>() else {
            return false;
        };
        self.store
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }
    fn stepped_up(&self, head: &HeaderMap) -> bool {
        self.session(head).is_some_and(|s| s.stepped_up())
    }
}

/// Licensing times are unix seconds.
fn now_secs() -> i64 {
    super::now_ms().div_euclid(1000)
}

struct Hosted {
    inner: Licensing,
    api: axum::Router,
    wiring: Wiring,
}

impl Plugin for Hosted {
    fn manifest(&self) -> &'static str {
        self.inner.manifest()
    }
    fn required_capabilities(&self) -> Vec<String> {
        self.inner.required_capabilities()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        self.inner.migrations()
    }
    fn routes(&self) -> Option<axum::Router> {
        self.inner.routes().map(|r| r.merge(self.api.clone()))
    }
    fn panels(&self) -> Vec<lilith_sdk::Panel> {
        self.inner.panels()
    }
    fn on_enable(&self) -> Result<(), String> {
        ensure_signer(&self.wiring).map(|_| ())
    }
}

/// Leases signed in the plugin's scoped context, one at a time: the seat count and the new
/// lease row are two statements, so concurrent calls could otherwise share the last seat.
fn leaser(w: &Wiring) -> routes_lease::Leaser {
    let (w, turn) = (w.clone(), std::sync::Mutex::new(()));
    let off = |e: String| Error::Store(lilith_store::Error::Refused(e));
    Arc::new(move |key, device| {
        let _turn = turn.lock().unwrap_or_else(|e| e.into_inner());
        let (plugins, host) = w.get().map_err(off)?;
        let scoped = plugins.scoped(ID, host).map_err(|e| off(e.to_string()))?;
        lease_for(&scoped.ctx(), key, device, Terms::default(), now_secs())
    })
}

/// The licensing plugin with its admin API wired and its enable hook bound to `wiring`
/// (read at enable time).
pub fn plugin(store: &Store, sessions: &Sessions, wiring: &Wiring) -> Arc<dyn Plugin> {
    // The prefix is a valid constant identifier, so this cannot fail.
    let handle = PluginStore::new(store.clone(), "licensing_").expect("licensing prefix");
    let sink: AuditSink =
        Arc::new(|c, e| crate::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data));
    let keys = Keys::new(handle.with_audit(sink), Arc::new(now_secs));
    let live = Live {
        sessions: sessions.clone(),
        store: store.clone(),
    };
    Arc::new(Hosted {
        inner: Licensing,
        api: routes::router(keys, Arc::new(live)).merge(routes_lease::router(leaser(wiring))),
        wiring: wiring.clone(),
    })
}

/// Make the signing key if there is none; returns the public key text.
pub fn ensure_signer(w: &Wiring) -> Result<String, String> {
    let (plugins, host) = w.get()?;
    let scoped = plugins.scoped(ID, host).map_err(|e| e.to_string())?;
    let ctx = scoped.ctx();
    ::licensing::signer::ensure(&ctx, now_secs()).map_err(|e| e.to_string())
}
