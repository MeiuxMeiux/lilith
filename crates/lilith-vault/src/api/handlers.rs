//! List, read metadata, set/replace and clear. No handler ever returns a value.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_auth::session::http::CsrfGuard;
use lilith_auth::session::Session;
use zeroize::{Zeroize, Zeroizing};

use super::gate::{deny, refused, vault_err, Human, Viewer};
use super::{esc, write, VaultApi};
use crate::SecretMeta;

pub(super) fn json(code: StatusCode, body: String) -> Response {
    (code, [(header::CONTENT_TYPE, "application/json")], body).into_response()
}

/// Metadata only. A cleared secret has an empty fingerprint.
fn render(m: &SecretMeta) -> String {
    format!(
        r#"{{"name":"{}","fingerprint":"{}","last4":"{}","key_version":{},"updated_ms":{},"cleared":{}}}"#,
        esc(&m.name),
        esc(&m.fingerprint),
        esc(&m.last4),
        m.key_version,
        m.updated_ms,
        m.fingerprint.is_empty()
    )
}

/// Append one audit row through the sink (never the value; probe rows). Callers answer
/// 500 when this is false. Set/replace/clear rows go in their write (`write.rs`).
pub(super) fn audited(api: &VaultApi, s: &Session, action: &str, name: &str, data: &str) -> bool {
    let actor = s.user.to_string();
    api.audit.append(&actor, action, name, data).is_ok()
}

pub(super) async fn list(State(api): State<VaultApi>, Viewer(s): Viewer) -> Response {
    if let Some(r) = refused(&api, s.user) {
        return r;
    }
    match api.vault.list() {
        Ok(all) => {
            let items: Vec<String> = all.iter().map(render).collect();
            json(
                StatusCode::OK,
                format!(r#"{{"secrets":[{}]}}"#, items.join(",")),
            )
        }
        Err(e) => vault_err(&e),
    }
}

pub(super) async fn meta(
    State(api): State<VaultApi>,
    Viewer(s): Viewer,
    Path(name): Path<String>,
) -> Response {
    if let Some(r) = refused(&api, s.user) {
        return r;
    }
    match api.vault.meta(&name) {
        Ok(Some(m)) => json(StatusCode::OK, render(&m)),
        Ok(None) => deny(StatusCode::NOT_FOUND, "not_found"),
        Err(e) => vault_err(&e),
    }
}

pub(super) async fn set(
    State(api): State<VaultApi>,
    Human(s): Human,
    _csrf: CsrfGuard,
    Path(name): Path<String>,
    body: Bytes,
) -> Response {
    if let Some(r) = refused(&api, s.user) {
        return r;
    }
    let value = wiped(body);
    wrote(write::set(
        &api.vault,
        api.audit_on,
        &s.user.to_string(),
        &name,
        &value,
    ))
}

/// SEC-V2: copy the body into a `Zeroizing` buffer at once and overwrite the original
/// (it is uniquely owned after extraction; a shared one is only dropped).
fn wiped(body: Bytes) -> Zeroizing<Vec<u8>> {
    let value = Zeroizing::new(body.to_vec());
    if let Ok(mut m) = body.try_into_mut() {
        m.as_mut().zeroize();
    }
    value
}

/// The response for a finished write: metadata, the vault's refusal, or 500 when the
/// audit append failed (the change was rolled back with it).
fn wrote(out: write::Wrote) -> Response {
    match out {
        write::Wrote::Done(m) => json(StatusCode::OK, render(&m)),
        write::Wrote::Vault(e) => vault_err(&e),
        write::Wrote::Audit => deny(StatusCode::INTERNAL_SERVER_ERROR, "audit"),
    }
}

pub(super) async fn clear(
    State(api): State<VaultApi>,
    Human(s): Human,
    _csrf: CsrfGuard,
    Path(name): Path<String>,
) -> Response {
    if let Some(r) = refused(&api, s.user) {
        return r;
    }
    wrote(write::clear(
        &api.vault,
        api.audit_on,
        &s.user.to_string(),
        &name,
    ))
}
