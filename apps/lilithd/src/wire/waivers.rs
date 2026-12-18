//! Waivers wiring (DD-04, feature `waivers`, off by default): the plugin over a store
//! handle walled to `waivers_` and audited to the kernel chain, signed copies in a
//! private object store under the data root (`<data>/waivers`, never the public media
//! dir), and its host: session cookie, live RBAC, session step-up, the peer address.
//! A member signs for themself and, with feature `household`, for the dependents their
//! household owns (live rows; without the feature, themself only).

use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::ConnectInfo;
use axum::http::{header, Extensions, HeaderMap};
use lilith_auth::session::{from_cookie_header, Session, Sessions};
use lilith_kernel::config::Loaded;
use lilith_plugin_waivers::{Dependent, Host, Waivers, WaiversPlugin};
use lilith_sdk::Plugin;
use lilith_storage::LocalStore;
use lilith_store::{AuditSink, PluginStore, Store, Ulid};

/// Sessions and live RBAC over lilithd's store.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds service handles, never printed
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

impl Host for Live {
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
    fn may_sign(&self, member: &str, dependent: &str) -> bool {
        #[cfg(feature = "household")]
        if crate::wire::household::owns(&self.store, member, dependent) {
            return true;
        }
        dependent == member
    }
    fn dependents(&self, member: &str) -> Vec<Dependent> {
        let Ok(user) = member.parse::<Ulid>() else {
            return Vec::new();
        };
        let name = self.store.read(|c| {
            c.opt::<(String,)>(
                "SELECT display_name FROM users WHERE id = ?1 AND deleted_at IS NULL",
                [user],
            )
        });
        let Ok(Some((name,))) = name else {
            return Vec::new();
        };
        #[allow(unused_mut)]
        let mut out = vec![Dependent {
            id: member.to_string(),
            name,
        }];
        #[cfg(feature = "household")]
        out.extend(
            crate::wire::household::kids(&self.store, member)
                .into_iter()
                .map(|(id, name)| Dependent { id, name }),
        );
        out
    }
    fn ip(&self, _: &HeaderMap, ext: &Extensions) -> String {
        ext.get::<ConnectInfo<SocketAddr>>()
            .map_or_else(String::new, |c| c.0.ip().to_string())
    }
}

/// The service over `store` (walled, audited) and the private copies dir.
pub fn service(store: &Store, loaded: &Loaded) -> Result<Waivers, String> {
    let handle = PluginStore::new(store.clone(), "waivers_").map_err(|e| e.to_string())?;
    let sink: AuditSink =
        Arc::new(|c, e| crate::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data));
    let dir = loaded.data.root().join("waivers");
    std::fs::create_dir_all(&dir).map_err(|e| format!("waivers dir: {e}"))?;
    let objects = LocalStore::new(&dir).map_err(|e| e.to_string())?;
    Ok(Waivers::new(
        handle.with_audit(sink),
        Arc::new(objects),
        Arc::new(crate::wire::now_ms),
    ))
}

/// The waivers plugin, its routes wired (bare plugin on a wiring failure, so migrations
/// still run and the gate still answers).
pub fn plugin(store: &Store, sessions: &Sessions, loaded: &Loaded) -> Arc<dyn Plugin> {
    let live = Live {
        sessions: sessions.clone(),
        store: store.clone(),
    };
    match service(store, loaded) {
        Ok(w) => Arc::new(WaiversPlugin::new(w, Arc::new(live))),
        Err(e) => {
            tracing::error!(error = %e, "waivers wiring failed; routes off");
            Arc::new(WaiversPlugin::default())
        }
    }
}
