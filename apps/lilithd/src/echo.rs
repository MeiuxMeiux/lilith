//! Echo wiring (W4-07b): OG cards, QR SVG, share tokens and the embed route at
//! `/p/echo/*` through the kernel gate (disabled = 404, rows kept). [`HostGate`] reads
//! the session cookie and `x-csrf-token`; `echo.share` is checked live in RBAC on every
//! call. Share create/revoke append to the audit chain in the same transaction. One process-wide card cache ([`cards`]) is shared by the routes and the site's
//! `OgImage` ([`og`]), so a page render registers the card its `og:image` names.

use std::sync::{Arc, OnceLock};

use axum::http::{header, HeaderMap};
use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Sessions, CSRF_HEADER};
use lilith_echo::embed::{ancestors, DEFAULT_ANCESTORS};
use lilith_echo::{Caller, Cards, Echo, EchoOg, EchoPlugin, Gate, Palette, Shares};
use lilith_kernel::config::Loaded;
use lilith_sdk::Plugin;
use lilith_store::{Store, Ulid};

/// Echo's [`Gate`] over lilithd's sessions and live RBAC.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct HostGate {
    sessions: Sessions,
    store: Store,
}

impl Gate for HostGate {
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

    fn can(&self, user: &str, perm: &str) -> bool {
        let Ok(user) = user.parse::<Ulid>() else {
            return false;
        };
        self.store
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }
}

/// The process-wide card cache (content-hash keyed, bounded).
pub fn cards() -> Arc<Cards> {
    static CARDS: OnceLock<Arc<Cards>> = OnceLock::new();
    CARDS.get_or_init(|| Arc::new(Cards::default())).clone()
}

/// Card colours from the default skin's tokens (Echo defaults if the pack fails).
pub fn palette() -> Palette {
    let pack = crate::skin::fonts().and_then(|f| crate::skin::pack(&f));
    pack.map(|p| Palette::from_tokens(&p.tokens))
        .unwrap_or_default()
}

/// `https://<domain>`, else `http://localhost` (same rule as the site).
pub fn origin(loaded: &Loaded) -> String {
    match &loaded.config.domain {
        Some(d) => format!("https://{}", d.to_ascii_lowercase()),
        None => "http://localhost".to_string(),
    }
}

/// The site's `OgImage` (`skin.og = Box::new(og(name, store))` where the site is
/// built): no `og:image` while echo is disabled, read live from `kernel_plugins`.
pub fn og(site_name: &str, store: &Store) -> EchoOg {
    let store = store.clone();
    EchoOg {
        cards: cards(),
        site: site_name.to_string(),
        palette: palette(),
        live: Some(Arc::new(move || {
            lilith_kernel::plugins::state::enabled(&store, lilith_echo::ID).unwrap_or(false)
        })),
    }
}

/// The echo plugin; `frame` is the embed route's frame-ancestors list (refused or
/// empty = `'self'`).
pub fn plugin_with(
    store: &Store,
    loaded: &Loaded,
    sessions: &Sessions,
    frame: &[&str],
) -> Arc<dyn Plugin> {
    let echo = Echo {
        cards: cards(),
        shares: Shares::new(store.clone(), Arc::new(crate::wire::now_ms)).with_audit(Arc::new(
            |c, e| crate::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data),
        )),
        gate: Arc::new(HostGate {
            sessions: sessions.clone(),
            store: store.clone(),
        }),
        origin: origin(loaded),
        frame: ancestors(frame),
    };
    Arc::new(EchoPlugin::new(echo))
}

/// The echo plugin with the default framing list (`'self'`).
pub fn plugin(store: &Store, loaded: &Loaded, sessions: &Sessions) -> Arc<dyn Plugin> {
    plugin_with(store, loaded, sessions, DEFAULT_ANCESTORS)
}
