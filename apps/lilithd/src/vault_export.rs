//! BETA-SEC-V7: `POST /admin/api/vault/export`, the vault master key for the owner.
//!
//! Held behind the `vault-export` cargo feature (off by default) until the keeper signs
//! off on the export shape (plan J2); without it the path answers 404 `vault_export_off`.
//! With it: a human session (any `Authorization` credential, so every agent token, is
//! 403), fresh step-up (401) and CSRF, then the live role must be owner (admin and the
//! rest: 403). The body is `{"passphrase": "..."}` (12+ characters); the answer is the
//! key as an age file under an age scrypt recipient for that passphrase, as a download.
//! The audit row names the actor and the key fingerprint only; nothing is written to disk.

use axum::routing::post;
use axum::Router;

use crate::state::AppState;

/// The one route.
pub const PATH: &str = "/admin/api/vault/export";

/// The route, a 404 stub while the feature is off.
#[cfg(not(feature = "vault-export"))]
pub fn routes() -> Router<AppState> {
    async fn off() -> axum::response::Response {
        crate::state::err(axum::http::StatusCode::NOT_FOUND, "vault_export_off")
    }
    Router::new().route(PATH, post(off))
}

/// The route (owner + step-up + CSRF).
#[cfg(feature = "vault-export")]
pub fn routes() -> Router<AppState> {
    Router::new().route(PATH, post(on::export))
}

#[cfg(feature = "vault-export")]
mod on {
    use axum::extract::State;
    use axum::http::{header, HeaderValue, StatusCode};
    use axum::response::{IntoResponse, Response};
    use axum::Json;
    use lilith_auth::rbac;
    use lilith_vault::api::Human;
    use lilith_vault::{MasterKey, VaultError};

    use crate::state::{err, internal, AppState};

    /// File name offered to the browser.
    const FILE: &str = "attachment; filename=\"vault-master.age\"";

    #[derive(serde::Deserialize)]
    pub struct Body {
        passphrase: String,
    }

    pub async fn export(State(st): State<AppState>, Human(s): Human, b: Json<Body>) -> Response {
        let role = st.store.read(|c| Ok(rbac::role_of(c, s.user)));
        match role {
            Ok(Ok(r)) if r == rbac::OWNER => {}
            Ok(Ok(_) | Err(rbac::Error::UnknownUser(_) | rbac::Error::Forbidden(_))) => {
                return err(StatusCode::FORBIDDEN, "owner_only")
            }
            Ok(Err(e)) => return internal(e),
            Err(e) => return internal(e),
        }
        let actor = s.user.to_string();
        // scrypt is deliberately slow: off the async workers.
        let job = move || seal(&st, &actor, &b.0.passphrase);
        match tokio::task::spawn_blocking(job).await {
            Ok(Ok(file)) => download(file),
            Ok(Err(r)) => *r,
            Err(e) => internal(e),
        }
    }

    /// Load, wrap, audit (fingerprint only); the file goes out only if the audit row landed.
    fn seal(st: &AppState, actor: &str, pass: &str) -> Result<Vec<u8>, Box<Response>> {
        let fail = |r: Response| Box::new(r);
        let key = MasterKey::load(&st.data).map_err(|e| fail(internal(e)))?;
        let file = key.export(pass).map_err(|e| match e {
            VaultError::Invalid(_) => fail(err(StatusCode::BAD_REQUEST, "weak_passphrase")),
            e => fail(internal(e)),
        })?;
        let data = serde_json::json!({ "fingerprint": key.fingerprint() }).to_string();
        let row = |c: &lilith_store::Conn<'_>| {
            crate::audit::append_on(c, actor, "vault.master.export", "vault.master", &data)
        };
        st.store.write(row).map_err(|e| fail(internal(e)))?;
        Ok(file)
    }

    fn download(file: Vec<u8>) -> Response {
        let mut r = (StatusCode::OK, file).into_response();
        let h = r.headers_mut();
        let ct = HeaderValue::from_static("application/octet-stream");
        h.insert(header::CONTENT_TYPE, ct);
        h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_static(FILE));
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        r
    }
}
