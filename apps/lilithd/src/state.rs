//! Shared route state: the store plus every service the admin API calls.

use std::sync::Arc;

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_auth::devices::Devices;
use lilith_auth::session::Sessions;
use lilith_auth::setup::Setup;
use lilith_auth::webauthn::Passkeys;
use lilith_kernel::plugins::Plugins;
use lilith_ledger::StoreLedger;
use lilith_sdk::Plugin;
use lilith_store::Store;

/// Everything a handler may need. Cheap to clone (all `Arc` or handle types).
#[derive(Clone)]
pub struct AppState {
    pub store: Store,
    pub product: String,
    /// Display name (config `title`, else `name`); shown in the admin shell header.
    pub title: String,
    /// Product slug (budget scope prefix).
    pub slug: String,
    pub sessions: Sessions,
    pub passkeys: Passkeys,
    pub devices: Devices,
    pub setup: Setup,
    pub ledger: Arc<StoreLedger>,
    /// The kernel registry (enabled flags live in `kernel_plugins`).
    pub plugins: Arc<Plugins>,
    /// The same compiled plugins, for their panels (the registry does not expose them).
    pub compiled: Arc<Vec<Arc<dyn Plugin>>>,
    /// Pack installer (`<data>/packs`, rows in `kernel_packs`).
    pub packs: Arc<lilith_kernel::packs::Installer>,
    /// In-flight budget for heavy admin work (pack install, font upload, plugin switch).
    pub heavy: crate::heavy::Budget,
    /// The product data root (`<data>`); uploads write new files under it, never delete.
    pub data: std::path::PathBuf,
    /// The configured passkey origin (`https://<domain>`), no trailing slash. Links
    /// shown to users are built from this, never from `Host`/`X-Forwarded-Host`.
    pub origin: String,
    /// This app's readiness checks and switches (DD-14), registered at boot.
    pub readiness: crate::wire::readiness::Readiness,
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("product", &self.product)
            .field("plugins", &self.plugins.ids())
            .finish_non_exhaustive()
    }
}

/// A JSON response with an explicit status.
pub fn json(code: StatusCode, body: serde_json::Value) -> Response {
    let mut res = (code, body.to_string()).into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    res
}

/// `{"error": code}` with a status. Codes are fixed strings, never user input.
pub fn err(code: StatusCode, what: &'static str) -> Response {
    json(code, serde_json::json!({ "error": what }))
}

/// Any internal failure: logged by kind, answered as an opaque 500.
pub fn internal(e: impl std::fmt::Display) -> Response {
    tracing::error!(error = %e, "internal error");
    err(StatusCode::INTERNAL_SERVER_ERROR, "internal")
}

/// Live RBAC check (never from a token): the user's role when they hold `perm`.
/// The refusal is boxed so `Result` stays small (clippy `result_large_err`).
pub fn role_with(
    st: &AppState,
    user: lilith_store::Ulid,
    perm: &str,
) -> Result<String, Box<Response>> {
    use lilith_auth::rbac;
    let r = st
        .store
        .read(|c| Ok(rbac::authorize(c, user, perm).and_then(|()| rbac::role_of(c, user))));
    match r {
        Ok(Ok(role)) => Ok(role),
        Ok(Err(rbac::Error::Forbidden(_) | rbac::Error::UnknownUser(_))) => {
            Err(Box::new(err(StatusCode::FORBIDDEN, "forbidden")))
        }
        Ok(Err(e)) => Err(Box::new(internal(e))),
        Err(e) => Err(Box::new(internal(e))),
    }
}
