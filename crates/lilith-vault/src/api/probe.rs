//! "Test this key": one cheap provider call through egress, using the stored value.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use lilith_auth::session::http::CsrfGuard;
use lilith_egress::{Request, Response as EgressResponse};

use super::gate::{deny, refused, vault_err, Human};
use super::handlers::{audited, json};
use super::{esc, VaultApi};

/// How to prove one secret works. `request` runs inside the vault's `use_secret`
/// closure and must only place the value into the outbound request (a header, say);
/// the request goes straight to `lilith-egress`, whose capability policy and ledger
/// apply. The provider's body is never echoed to the caller.
pub trait Probe: Send + Sync {
    /// One cheap request (a whoami / ping) authenticated with `secret`.
    fn request(&self, secret: &[u8]) -> Request;
    /// Did the provider accept the key? Default: any 2xx.
    fn accepted(&self, resp: &EgressResponse) -> bool {
        (200..300).contains(&resp.status)
    }
}

pub(super) async fn test_key(
    State(api): State<VaultApi>,
    Human(s): Human,
    _csrf: CsrfGuard,
    Path(name): Path<String>,
) -> Response {
    if let Some(r) = refused(&api, s.user) {
        return r;
    }
    let Some(probe) = api.probes.get(&name).cloned() else {
        return deny(StatusCode::NOT_FOUND, "no_probe");
    };
    let req = match api
        .vault
        .handle(&name)
        .and_then(|h| api.vault.use_secret(&h, |b| probe.request(b)))
    {
        Ok(r) => r,
        Err(e) => return vault_err(&e),
    };
    let (ok, status) = match api.egress.send(req).await {
        Ok(r) => (probe.accepted(&r), r.status),
        Err(_) => (false, 0),
    };
    let data = format!(r#"{{"ok":{ok},"status":{status}}}"#);
    if !audited(&api, &s, "vault.test", &name, &data) {
        return deny(StatusCode::INTERNAL_SERVER_ERROR, "audit");
    }
    let body = format!(r#"{{"name":"{}","ok":{ok},"status":{status}}}"#, esc(&name));
    json(StatusCode::OK, body)
}
