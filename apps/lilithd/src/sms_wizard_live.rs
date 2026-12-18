//! W5-09b handlers (feature `sms`): gate (plugin on, signed in, live `sms.manage`), the
//! wizard over the walled store and live settings, and the page render.

use std::sync::Arc;

use axum::extract::{RawQuery, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Extension;
use lilith_auth::session::Session;
use lilith_ledger::prices::Prices;
use lilith_ledger::{Period, StoreLedger};
use lilith_plugin_sms::{config_from, system_clock, A2p, A2pProvider, MANAGE_PERM};

use super::page::{self, View};
use crate::state::AppState;

#[derive(Clone)]
pub struct St {
    pub app: AppState,
    pub provider: Option<Arc<dyn A2pProvider>>,
}

fn settings(st: &St) -> Option<String> {
    let q = "SELECT json FROM plugin_settings_revs WHERE plugin = ?1 ORDER BY rev DESC LIMIT 1";
    let row = st.app.store.read(|c| c.opt::<(String,)>(q, ["sms"]));
    row.ok().flatten().map(|r| r.0)
}

pub(super) fn wizard(st: &St) -> A2p {
    let store = crate::wire::sms::walled(&st.app.store);
    let ledger = Arc::new(StoreLedger::clone(&st.app.ledger));
    let cfg = config_from(settings(st).as_deref());
    A2p::new(
        store,
        st.provider.clone(),
        ledger,
        cfg,
        Prices::builtin(),
        system_clock(),
    )
}

fn plain(code: StatusCode, text: &'static str) -> Response {
    (code, [(header::CACHE_CONTROL, "no-store")], text).into_response()
}

/// Plugin on (else 404), signed in (401), `sms.manage` read live from the database (403).
pub(super) fn gate(st: &St, s: Option<Extension<Session>>) -> Result<Session, Box<Response>> {
    if !st.app.plugins.is_enabled("sms").unwrap_or(false) {
        return Err(Box::new(StatusCode::NOT_FOUND.into_response()));
    }
    let Some(Extension(s)) = s else {
        return Err(Box::new(plain(StatusCode::UNAUTHORIZED, "Sign in first.")));
    };
    let plugin_perm = MANAGE_PERM; // a plugin perm (registered on enable): a runtime value
    let ok = st
        .app
        .store
        .read(|c| Ok(crate::perms::allowed(c, s.user, plugin_perm).unwrap_or(false)));
    match ok.unwrap_or(false) {
        true => Ok(s),
        false => Err(Box::new(plain(
            StatusCode::FORBIDDEN,
            "You do not have sms.manage.",
        ))),
    }
}

/// Render the page for `s` with an optional result code.
pub(super) fn show(
    st: &St,
    s: &Session,
    h: &HeaderMap,
    code: StatusCode,
    flash: Option<&str>,
) -> Response {
    let plans = match wizard(st).plans() {
        Ok(p) => p,
        Err(_) => return plain(StatusCode::INTERNAL_SERVER_ERROR, "A2P plans unreadable."),
    };
    let q = "SELECT ts, action, target, data FROM audit_log
             WHERE action LIKE 'sms.a2p_%' ORDER BY seq DESC LIMIT 20";
    let audit = st
        .app
        .store
        .read(|c| c.all::<(i64, String, String, String)>(q, []));
    let cookie = h.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let looks = crate::ui::Looks::new(st.app.store.clone()).ok();
    let v = View {
        provider: st
            .provider
            .as_ref()
            .map(|p| if p.is_live() { "live" } else { "fake" }),
        plans,
        audit: audit.unwrap_or_default(),
        cap: st
            .app
            .ledger
            .cap(lilith_plugin_sms::A2P_SCOPE, Period::Month)
            .ok()
            .flatten(),
        stepped_up: s.stepped_up(),
        csrf: s.csrf(),
        flash: flash.and_then(super::say::flash),
        worn: looks.map(|l| l.wear(Some(s.user), cookie)),
    };
    let hd = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (code, hd, page::html(&v)).into_response()
}

pub async fn page(
    State(st): State<St>,
    s: Option<Extension<Session>>,
    RawQuery(q): RawQuery,
    h: HeaderMap,
) -> Response {
    let s = match gate(&st, s) {
        Ok(s) => s,
        Err(r) => return *r,
    };
    let r = q.as_deref().and_then(|q| q.strip_prefix("r="));
    show(&st, &s, &h, StatusCode::OK, r)
}
