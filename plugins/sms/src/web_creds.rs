//! `GET /admin/credentials` (BURN-LILITH-L1-06, `sms.manage` read live): whose texting keys
//! the product uses, what is still missing, the sender, the vault key as fingerprint and
//! last four (never its value) and the `sms:send` cap. The host builds it from settings and
//! vault metadata ([`crate::Host::credentials`]); the plugin never reads either.

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use serde::Serialize;

use crate::web::{error, js, St};
use crate::web_gate::{staff, Need};

/// The provider key as the vault describes it: never the value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyMeta {
    pub fingerprint: String,
    pub last4: String,
}

/// What the SMS setup panel shows about the product's texting keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CredStatus {
    /// `off`, `house` or `byo`.
    pub mode: &'static str,
    /// True only for `byo` with nothing missing.
    pub ready: bool,
    /// Plain-word gaps, empty when ready.
    pub missing: Vec<String>,
    pub sender: String,
    /// `None` when the vault holds no provider key.
    pub key: Option<KeyMeta>,
    /// The `sms:send` month cap in micro-dollars ($0 refuses every send).
    pub cap_micros: u64,
}

impl Default for CredStatus {
    /// Texting off: the status of a host that wires no credentials.
    fn default() -> Self {
        Self {
            mode: "off",
            ready: false,
            missing: vec!["texting is off".into()],
            sender: String::new(),
            key: None,
            cap_micros: 0,
        }
    }
}

async fn get_creds(State(s): State<St>, req: Request) -> Response {
    if let Err(r) = staff(&s, req.headers(), Need::Read) {
        return *r;
    }
    match serde_json::to_value(s.host.credentials()) {
        Ok(v) => js(StatusCode::OK, &v),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "sms.failed"),
    }
}

/// The credential status route.
pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/admin/credentials", get(get_creds))
        .with_state(st)
}
