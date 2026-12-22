//! Routes under `/p/intake` (W5-07b) behind the kernel gate (disabled = 404, rows kept):
//! public form/slots, quote + booking, audited admin (`intake.manage`). No mail sent here.

use std::{fmt, sync::Arc};

use axum::extract::{Path, Request, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Panel, Plugin};
use lilith_store::Store;
use serde_json::{json, Value};

use crate::model::{system_clock, Clock};
use crate::web_host::{AuditFn, Host};
use crate::{Intake, IntakeError, IntakePlugin};

/// Route state: the service (live settings via the host), the host and audit ports.
#[derive(Clone)]
pub(crate) struct St {
    pub intake: Intake,
    pub host: Arc<dyn Host>,
    pub audit: AuditFn,
}

/// A JSON response that is never cached.
pub(crate) fn js(code: StatusCode, v: &Value) -> Response {
    let hs = [
        (header::CONTENT_TYPE, "application/json"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (code, hs, v.to_string()).into_response()
}

/// `{"error": code}` with `status`.
pub(crate) fn error(code: StatusCode, err: &str) -> Response {
    js(code, &json!({ "error": err }))
}

/// A library refusal as a typed status + code; a store failure is a bare 500.
pub(crate) fn failed(e: &IntakeError) -> Response {
    use IntakeError as E;
    let (code, name) = match e {
        E::Unknown(_) => (StatusCode::NOT_FOUND, "intake.unknown"),
        E::Illegal { .. } => (StatusCode::CONFLICT, "intake.illegal"),
        E::NoQuote => (StatusCode::CONFLICT, "intake.no_quote"),
        E::Taken => (StatusCode::CONFLICT, "intake.taken"),
        E::DayFull { .. } => (StatusCode::CONFLICT, "intake.day_full"),
        E::QuoteExpired { .. } => (StatusCode::GONE, "intake.quote_expired"),
        E::Blocked { .. } => (StatusCode::UNPROCESSABLE_ENTITY, "intake.blocked"),
        E::OutsideHours => (StatusCode::UNPROCESSABLE_ENTITY, "intake.outside_hours"),
        E::TooSoon { .. } => (StatusCode::UNPROCESSABLE_ENTITY, "intake.too_soon"),
        E::TooShort { .. } => (StatusCode::UNPROCESSABLE_ENTITY, "intake.too_short"),
        E::TooFar { .. } => (StatusCode::UNPROCESSABLE_ENTITY, "intake.too_far"),
        E::TooManyOpen { .. } => (StatusCode::CONFLICT, "intake.too_many_open"),
        E::EmailLimited => (StatusCode::TOO_MANY_REQUESTS, "intake.email_limited"),
        E::RequestsOff => (StatusCode::NOT_FOUND, "intake.requests_off"),
        E::Pricing(_) => (StatusCode::UNPROCESSABLE_ENTITY, "intake.pricing"),
        E::Invalid(_) => (StatusCode::UNPROCESSABLE_ENTITY, "intake.invalid"),
        E::Store(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    error(code, name)
}

/// The intake plugin with every route wired over the host's store and services.
#[derive(Clone)]
pub struct IntakeWeb {
    st: St,
}

impl IntakeWeb {
    /// Intake over `store` on the real clock; settings are read live through `host`.
    pub fn new(store: Store, host: Arc<dyn Host>, audit: AuditFn) -> Self {
        Self::with_clock(store, host, audit, system_clock())
    }

    pub fn with_clock(store: Store, host: Arc<dyn Host>, audit: AuditFn, clock: Clock) -> Self {
        let (h, b, sh) = (host.clone(), host.clone(), host.clone());
        let intake = Intake::with_clock(store, Arc::new(move || h.settings()), clock)
            .with_busy(Arc::new(move |s, e| b.busy(s, e)))
            .with_shared(Arc::new(move |c, s, e| sh.shared(c, s, e)));
        Self {
            st: St {
                intake,
                host,
                audit,
            },
        }
    }
}

impl fmt::Debug for IntakeWeb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IntakeWeb").finish_non_exhaustive()
    }
}

impl Plugin for IntakeWeb {
    fn manifest(&self) -> &'static str {
        IntakePlugin.manifest()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        IntakePlugin.migrations()
    }
    fn settings_schema(&self) -> Option<&'static str> {
        IntakePlugin.settings_schema()
    }
    fn panels(&self) -> Vec<Panel> {
        IntakePlugin.panels()
    }
    fn routes(&self) -> Option<Router> {
        let r = ping()
            .merge(crate::web_public::router(self.st.clone()))
            .merge(crate::web_quote::router(self.st.clone()))
            .merge(crate::web_admin::router(self.st.clone()))
            .merge(crate::web_badge::router(self.st.clone()))
            .merge(crate::request::router(self.st.clone()))
            .merge(crate::inquiry::router(self.st.clone()))
            .merge(
                Router::new()
                    .route("/form/{kind}", get(form))
                    .with_state(self.st.clone()),
            );
        Some(r)
    }
}

/// `GET /form/{kind}` (throttled): `{"fields": {...}}`, the hidden bot-check fields a
/// stranger posts back with the inquiry or booking form. Unknown kind: 404.
async fn form(State(s): State<St>, Path(kind): Path<String>, req: Request) -> Response {
    if let Err(r) = crate::web_gate::throttle(&s, &req) {
        return *r;
    }
    if !crate::web_host::FORMS.contains(&kind.as_str()) {
        return error(StatusCode::NOT_FOUND, "intake.unknown_form");
    }
    let f: serde_json::Map<String, Value> = s
        .host
        .form(&kind)
        .into_iter()
        .map(|(k, v)| (k, v.into()))
        .collect();
    js(StatusCode::OK, &json!({ "fields": f }))
}

/// `GET /ping`, mounted with or without the host wired.
pub(crate) fn ping() -> Router {
    Router::new().route("/ping", get(|| async { "intake" }))
}
