//! Events wiring (DS-10): the service over a store handle walled to `events_` and audited
//! to the kernel chain, the caller port (session cookie, RBAC read live) and the site
//! identity (domain for ICS UIDs, product name for the calendar and JSON-LD).

pub mod fill; // site event blocks
pub mod poster; // DS-48 poster renderer

use std::sync::Arc;

use axum::http::{header, HeaderMap};
use lilith_auth::session::{from_cookie_header, Sessions};
use lilith_kernel::config::Loaded;
use lilith_plugin_events::{Events, EventsWeb, Host, Site};
use lilith_sdk::Plugin;
use lilith_store::{AuditSink, PluginStore, Store, Ulid};

/// The caller port over lilithd's sessions and live RBAC.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct EventsHost {
    sessions: Sessions,
    store: Store,
}

impl Host for EventsHost {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        let token = head
            .get_all(header::COOKIE)
            .iter()
            .find_map(|v| v.to_str().ok().and_then(from_cookie_header))?;
        let s = self.sessions.resolve(&self.store, token).ok()?;
        Some(s.user.to_string())
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        let Ok(user) = member.parse::<Ulid>() else {
            return false;
        };
        self.store
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }
    fn poster(
        &self,
        content: &std::collections::BTreeMap<String, String>,
        size: &str,
    ) -> Option<Vec<u8>> {
        poster::png(content, size)
    }
}

/// The service over `store`: walled to `events_`, audited to the kernel chain.
pub fn service(store: &Store) -> Events {
    // The prefix is a valid constant identifier, so this cannot fail.
    let handle = PluginStore::new(store.clone(), "events_").expect("events prefix");
    let sink: AuditSink =
        Arc::new(|c, e| crate::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data));
    Events::new(handle.with_audit(sink), Arc::new(super::now_ms))
}

/// The events plugin over `store`, every route wired.
pub fn plugin(store: &Store, sessions: &Sessions, loaded: &Loaded) -> Arc<dyn Plugin> {
    let host = EventsHost {
        sessions: sessions.clone(),
        store: store.clone(),
    };
    let site = Site {
        host: loaded
            .config
            .domain
            .clone()
            .unwrap_or_else(|| "localhost".into()),
        name: loaded.config.name.clone(),
    };
    Arc::new(EventsWeb::new(service(store), Arc::new(host), site))
}
