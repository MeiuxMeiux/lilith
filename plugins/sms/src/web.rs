//! Routes under `/p/sms` (W5-11b), mounted through the host's kernel gate: disabled =
//! 404, rows kept. [`crate::web_hook`] serves the two signed provider webhooks (no
//! session, no CSRF: the HMAC is the credential); [`crate::web_admin`] the admin routes
//! behind `sms.manage`. Settings are read on every request; the price comes from the
//! one price table; the provider and ledger come from the host.

use std::fmt;
use std::sync::Arc;

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Panel, Plugin};
use lilith_store::PluginStore;
use serde_json::{json, Value};

use crate::web_host::{config_from, hook_secret_name, Caller, Host};
use crate::{system_clock, Clock, Sms, SmsPlugin};

/// Route state: the walled store (audit sink installed by the host), the host port and
/// the clock.
#[derive(Clone)]
pub(crate) struct St {
    pub store: PluginStore,
    pub host: Arc<dyn Host>,
    pub clock: Clock,
}

impl St {
    /// The service over the settings saved right now.
    pub fn live(&self) -> Sms {
        let cfg = config_from(self.host.settings().as_deref());
        let (p, b, k) = (self.host.provider(), self.host.budget(), self.host.sealer());
        Sms::new(self.store.clone(), p, b, k, cfg, self.clock.clone())
    }

    /// The vault secret name that signs webhooks, from the settings saved right now.
    pub fn secret_name(&self) -> String {
        hook_secret_name(self.host.settings().as_deref())
    }

    /// The signed-in caller, or 401.
    pub fn caller(&self, head: &axum::http::HeaderMap) -> Result<Caller, StatusCode> {
        self.host.who(head).ok_or(StatusCode::UNAUTHORIZED)
    }
}

/// A JSON response that is never cached.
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

/// The SMS plugin with every route wired over the host's store and services.
#[derive(Clone)]
pub struct SmsWeb {
    st: St,
}

impl SmsWeb {
    /// Routes over `store` (walled to `sms_` by the host, with the kernel audit sink
    /// installed: admin writes commit their chain row through it) and the host's services.
    pub fn new(store: PluginStore, host: Arc<dyn Host>) -> Self {
        let clock = system_clock();
        Self {
            st: St { store, host, clock },
        }
    }

    /// Replace the clock (tests: quiet hours and the day cap use it).
    pub fn with_clock(mut self, clock: Clock) -> Self {
        self.st.clock = clock;
        self
    }
}

impl fmt::Debug for SmsWeb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmsWeb").finish_non_exhaustive()
    }
}

impl Plugin for SmsWeb {
    fn manifest(&self) -> &'static str {
        SmsPlugin.manifest()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        SmsPlugin.migrations()
    }
    fn settings_schema(&self) -> Option<&'static str> {
        SmsPlugin.settings_schema()
    }
    fn routes(&self) -> Option<Router> {
        let r = ping()
            .merge(crate::web_hook::router(self.st.clone()))
            .merge(crate::web_admin::router(self.st.clone()))
            .merge(crate::web_creds::router(self.st.clone()))
            .merge(crate::web_help::router(self.st.clone()))
            .merge(crate::web_twilio::router(self.st.clone()));
        Some(r)
    }
    /// One admin panel (W6-07e): `li-sms-setup`, nav entry `setup` behind `sms.manage`.
    fn panels(&self) -> Vec<Panel> {
        vec![Panel {
            id: "setup".into(),
            title: "SMS setup".into(),
        }]
    }
}

/// `GET /ping`, mounted with or without the host wired.
pub(crate) fn ping() -> Router {
    Router::new().route("/ping", get(|| async { "sms ok" }))
}
