//! Visits wiring (OH-02): the plugin over a store handle walled to `visits_` and audited
//! to the kernel chain, its API host (session cookie, live RBAC, session step-up), and
//! [`wrap`]: the count hook (enabled only; never staff, curtain preview or curtain down;
//! bounded queue, drop on full). Feature `visits` off (default): [`wrap`] is a no-op.

#[cfg(not(feature = "visits"))]
use axum::Router;

/// The app wrapped in the count hook (feature `visits`), else untouched.
#[cfg(not(feature = "visits"))]
pub fn wrap(_: &crate::Booted, app: Router) -> Router {
    app
}

#[cfg(feature = "visits")]
pub use on::{plugin, wrap};

#[cfg(feature = "visits")]
mod on {
    use std::sync::Arc;

    use axum::http::{header, HeaderMap};
    use axum::middleware::from_fn_with_state;
    use axum::Router;
    use lilith_auth::session::{from_cookie_header, Session, Sessions};
    use lilith_kernel::plugins::Plugins;
    use lilith_plugin_visits::{layer, Counter, Hook, Host, Tally, Visits, Watch, ID};
    use lilith_sdk::Plugin;
    use lilith_store::{AuditSink, PluginStore, Store, Ulid};

    /// The tally over `store`: walled to `visits_`, audited to the kernel chain.
    fn tally(store: &Store) -> Tally {
        // The prefix is a valid constant identifier, so this cannot fail.
        let handle = PluginStore::new(store.clone(), "visits_").expect("visits prefix");
        let sink: AuditSink =
            Arc::new(|c, e| crate::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data));
        Tally::new(handle.with_audit(sink), Arc::new(crate::wire::now_ms))
    }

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
    }

    /// The visits plugin over `store`, its API wired.
    pub fn plugin(store: &Store, sessions: &Sessions) -> Arc<dyn Plugin> {
        let live = Live {
            sessions: sessions.clone(),
            store: store.clone(),
        };
        Arc::new(Visits::new(tally(store), Arc::new(live)))
    }

    #[allow(missing_debug_implementations)]
    struct Eyes {
        live: Live,
        plugins: Arc<Plugins>,
    }

    impl Watch for Eyes {
        fn on(&self) -> bool {
            self.plugins.is_enabled(ID).unwrap_or(false)
        }
        fn skip(&self, head: &HeaderMap) -> bool {
            curtained(&self.live.store, &self.plugins, head) || self.staff(head)
        }
    }

    impl Eyes {
        /// Signed in as anything but a plain member.
        fn staff(&self, head: &HeaderMap) -> bool {
            let Some(s) = self.live.session(head) else {
                return false;
            };
            let role = self
                .live
                .store
                .read(|c| Ok(lilith_auth::rbac::role_of(c, s.user).unwrap_or_default()));
            role.map_or(true, |r| r != "member")
        }
    }

    /// A curtain preview cookie, or the curtain down (fail closed: not counted).
    #[cfg(feature = "curtain")]
    fn curtained(store: &Store, plugins: &Plugins, head: &HeaderMap) -> bool {
        use lilith_plugin_curtain::gate::cookie_token;
        let cookies = head.get_all(header::COOKIE).iter();
        if cookie_token(cookies.filter_map(|v| v.to_str().ok())).is_some() {
            return true;
        }
        let id = crate::wire::curtain::ID;
        plugins.is_enabled(id).unwrap_or(false)
            && crate::wire::curtain::service(store)
                .state()
                .map_or(true, |s| s.on)
    }

    #[cfg(not(feature = "curtain"))]
    fn curtained(_: &Store, _: &Plugins, _: &HeaderMap) -> bool {
        false
    }

    /// The whole app behind the count hook; the worker thread starts here.
    pub fn wrap(b: &crate::Booted, app: Router) -> Router {
        let st = &b.state;
        let Ok(counter) = Counter::spawn(tally(&st.store)) else {
            tracing::error!("visits: worker thread did not start; nothing is counted");
            return app;
        };
        let live = Live {
            sessions: st.sessions.clone(),
            store: st.store.clone(),
        };
        let watch = Arc::new(Eyes {
            live,
            plugins: st.plugins.clone(),
        });
        app.layer(from_fn_with_state(Hook { counter, watch }, layer::count))
    }
}
