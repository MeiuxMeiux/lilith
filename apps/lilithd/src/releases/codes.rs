//! BETA-REL-01b unlock codes (CSRF; each audited `releases.code_<what>`):
//! - POST /admin/api/releases/codes {label} (step-up) -> {code, fingerprint}; shown once
//! - POST /admin/api/releases/codes/{fp}/revoke -> {revoked}

use axum::extract::{Path, State};
use axum::response::Response;
use axum::Json;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use lilith_plugin_releases::codes::fingerprint;
use serde::Deserialize;
use serde_json::json;

use super::admin::{audited, gate, refuse, St};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Label {
    label: String,
}

pub(super) async fn mint(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<Label>,
) -> Response {
    if let Err(r) = gate(&st, &s, true) {
        return *r;
    }
    match st.shelf.mint_code(&b.label) {
        Ok(code) => {
            let fp = fingerprint(&code);
            let data = json!({ "label": b.label.trim() });
            audited(
                &st,
                &s,
                "code_mint",
                &fp,
                data,
                json!({ "code": code, "fingerprint": fp }),
            )
        }
        Err(e) => refuse(&e),
    }
}

pub(super) async fn revoke(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(fp): Path<String>,
) -> Response {
    if let Err(r) = gate(&st, &s, false) {
        return *r;
    }
    match st.shelf.revoke_code(&fp) {
        Ok(n) => audited(
            &st,
            &s,
            "code_revoke",
            &fp,
            json!({ "revoked": n }),
            json!({ "revoked": n }),
        ),
        Err(e) => refuse(&e),
    }
}
