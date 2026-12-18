//! Curtain wiring (DS-22): the service over a store handle walled to `curtain_` and
//! audited to the kernel chain, the caller port (session cookie, RBAC read live), and
//! [`wrap`]: one layer around the whole app. While the plugin is enabled and the switch
//! is on, every curtained path (pages, media, feeds, plugin pages, odd paths) answers
//! the teaser content page in place, unless a live preview cookie or a staff session
//! (`curtain.preview`) lets it by. Admin, [`HOOKS`] plugins' hooks, health and static code
//! assets pass. `/robots.txt` disallows all; every answer has `X-Robots-Tag: noindex`.

use axum::extract::{Request, State};
use axum::http::{header, HeaderMap};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::Response;
use axum::Router;
use lilith_auth::session::{from_cookie_header, Sessions};
use lilith_kernel::plugins::Plugins;
use lilith_plugin_curtain::gate::{self, Lane};
use lilith_plugin_curtain::layer;
use lilith_plugin_curtain::service::DEFAULT_TEASER;
use lilith_plugin_curtain::{Curtain, CurtainWeb, Host};
use lilith_sdk::Plugin;
use lilith_store::{AuditSink, PluginStore, Store, Ulid};
use std::sync::Arc;

/// Plugin id (also its table prefix and permission namespace).
pub const ID: &str = "curtain";
/// Operator verbs (`<bin> curtain on|off|status|link`), no owner needed (DS-34).
pub mod op;
/// Staff who see the real site while the curtain is down.
pub const PREVIEW: &str = "curtain.preview";
/// Plugins that mount `/p/<id>/hooks/..` (provider webhooks): the only open hooks lanes.
pub const HOOKS: &[&str] = &["mail"];

/// The caller port over lilithd's sessions and live RBAC.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // service handles, never printed
pub struct CurtainHost {
    sessions: Sessions,
    store: Store,
}

impl Host for CurtainHost {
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
}

/// The service over `store`: walled to `curtain_`, audited to the kernel chain.
pub fn service(store: &Store) -> Curtain {
    // The prefix is a valid constant identifier, so this cannot fail.
    let handle = PluginStore::new(store.clone(), "curtain_").expect("curtain prefix");
    let sink: AuditSink =
        Arc::new(|c, e| crate::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data));
    Curtain::new(handle.with_audit(sink), Arc::new(super::now_ms))
}

/// The teaser slug while the plugin is enabled (switch on or off): never a page of the
/// open site, so the sitemap, RSS and llms.txt leave it out (OH-29).
pub fn teaser(store: &Store, plugins: &Plugins) -> Option<String> {
    let on = plugins.is_enabled(ID).unwrap_or(false);
    let st = on.then(|| service(store).state().ok());
    st.flatten().map(|s| s.teaser)
}
/// The curtain plugin over `store`, every route wired.
pub fn plugin(store: &Store, sessions: &Sessions) -> Arc<dyn Plugin> {
    let host = CurtainHost {
        sessions: sessions.clone(),
        store: store.clone(),
    };
    Arc::new(CurtainWeb::new(service(store), Arc::new(host)))
}

#[derive(Clone)]
#[allow(missing_debug_implementations)]
struct Gate {
    svc: Curtain,
    plugins: Arc<Plugins>,
    host: CurtainHost,
}

/// The whole app behind the curtain layer.
pub fn wrap(b: &crate::Booted, app: Router) -> Router {
    let st = &b.state;
    let host = CurtainHost {
        sessions: st.sessions.clone(),
        store: st.store.clone(),
    };
    let g = Gate {
        svc: service(&st.store),
        plugins: st.plugins.clone(),
        host,
    };
    app.layer(from_fn_with_state(g, layer))
}

async fn layer(State(g): State<Gate>, req: Request, next: Next) -> Response {
    if !g.plugins.is_enabled(ID).unwrap_or(false) {
        return next.run(req).await;
    }
    let teaser = match g.svc.state() {
        Ok(s) if !s.on => return next.run(req).await,
        Ok(s) => s.teaser,
        Err(_) => DEFAULT_TEASER.to_string(), // fail closed
    };
    let lane = gate::lane(req.uri().path(), HOOKS);
    let mut res = match lane {
        Lane::Open => next.run(req).await,
        Lane::Robots => layer::robots(),
        Lane::Curtained if g.lets_by(req.headers()) => {
            let res = next.run(req).await;
            #[cfg(feature = "content")] // the pin mount needs the site islands loader
            let res = match g.plugins.is_enabled("tickets").unwrap_or(false) {
                true => super::feedback_pin::inject(res).await,
                false => res,
            };
            res
        }
        Lane::Curtained => layer::teaser(req, next, &teaser).await,
    };
    layer::mark(&mut res, lane);
    res
}

impl Gate {
    /// A live preview cookie, or a signed-in member holding `curtain.preview`.
    fn lets_by(&self, head: &HeaderMap) -> bool {
        let cookies = head
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok());
        if gate::cookie_token(cookies).is_some_and(|t| self.svc.valid(t).is_some()) {
            return true;
        }
        self.host
            .who(head)
            .is_some_and(|id| self.host.can(&id, PREVIEW))
    }
}
