//! Routes under `/p/credits` (W5-05b), mounted through the host's kernel gate: disabled
//! = 404, rows kept. [`crate::web_me`] serves the signed-in member's own balance and
//! history; [`crate::web_admin`] the audited admin grants behind `credits.grant`.
//! There is no public reserve: reserve, settle and release stay library calls for other
//! plugins. Limits come from the host's settings, read on every request.

use std::fmt;
use std::sync::Arc;

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};
use serde_json::{json, Value};

use crate::web_host::{config_from, Caller, Host};
use crate::{Credits, CreditsPlugin};

/// Route state: the service (its walled store, clock and audit sink) and the host port.
#[derive(Clone)]
pub(crate) struct St {
    pub credits: Credits,
    pub host: Arc<dyn Host>,
}

impl St {
    /// The service with limits from the settings saved right now.
    pub fn live(&self) -> Credits {
        let cfg = config_from(self.host.settings().as_deref());
        Credits::with_clock(self.credits.store.clone(), cfg, self.credits.clock.clone())
    }

    /// The signed-in caller, or 401.
    pub fn caller(&self, head: &axum::http::HeaderMap) -> Result<Caller, StatusCode> {
        self.host.who(head).ok_or(StatusCode::UNAUTHORIZED)
    }
}

/// A JSON response that is never cached (balances are per member and change).
pub(crate) fn js(code: StatusCode, v: &Value) -> Response {
    let mut r = (code, v.to_string()).into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// `{"error": code}` with `status`.
pub(crate) fn error(code: StatusCode, err: &str) -> Response {
    js(code, &json!({ "error": err }))
}

/// A library error: `Invalid` is 422 `credits.invalid`, anything else 500.
pub(crate) fn failed(e: &crate::CreditError) -> Response {
    match e {
        crate::CreditError::Invalid(_) => {
            error(StatusCode::UNPROCESSABLE_ENTITY, "credits.invalid")
        }
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The credits plugin with every route wired over the host's store and services.
#[derive(Clone)]
pub struct CreditsWeb {
    st: St,
}

impl CreditsWeb {
    /// `credits` supplies the store and clock; limits are read live through `host`.
    pub fn new(credits: Credits, host: Arc<dyn Host>) -> Self {
        Self {
            st: St { credits, host },
        }
    }
}

impl fmt::Debug for CreditsWeb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CreditsWeb").finish_non_exhaustive()
    }
}

impl Plugin for CreditsWeb {
    fn manifest(&self) -> &'static str {
        CreditsPlugin.manifest()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        CreditsPlugin.migrations()
    }
    fn settings_schema(&self) -> Option<&'static str> {
        CreditsPlugin.settings_schema()
    }
    fn routes(&self) -> Option<Router> {
        let r = ping()
            .merge(crate::web_me::router(self.st.clone()))
            .merge(crate::web_admin::router(self.st.clone()));
        Some(r)
    }
}

/// `GET /ping`, mounted with or without the host wired.
pub(crate) fn ping() -> Router {
    Router::new().route("/ping", get(|| async { "credits ok" }))
}
