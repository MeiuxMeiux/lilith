//! Member routes: sign a version for a dependent (drawn or typed-only, initials on key
//! clauses) and attest a field, both only for someone the member may sign for.

use axum::extract::{Path, State};
use axum::http::{header, Extensions, HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::model::SignIn;
use crate::routes::{fail, gate, out, St};

pub(crate) fn router() -> Router<St> {
    Router::new()
        .route("/api/docs/{slug}/sign", post(sign))
        .route("/api/attest", post(attest))
}

#[derive(Deserialize)]
struct SignBody {
    n: i64,
    dependent: String,
    typed_name: String,
    /// Empty = signed by typed name only.
    #[serde(default)]
    sig_path: String,
    /// Clause id to initials, for every `[initials]` clause.
    #[serde(default)]
    initials: std::collections::BTreeMap<String, String>,
}

async fn sign(
    State(st): State<St>,
    head: HeaderMap,
    ext: Extensions,
    Path(slug): Path<String>,
    Json(b): Json<SignBody>,
) -> Response {
    out((|| {
        let who = gate(&st, &head, None)?;
        if !st.1.may_sign(&who, &b.dependent) {
            return Err((StatusCode::FORBIDDEN, "not_guardian"));
        }
        let (ip, ua) = (
            st.1.ip(&head, &ext),
            head.get(header::USER_AGENT)
                .and_then(|v| v.to_str().ok())
                .unwrap_or(""),
        );
        let initials: Vec<(String, String)> = b.initials.into_iter().collect();
        let s = SignIn {
            slug: &slug,
            n: b.n,
            signer: &who,
            dependent: &b.dependent,
            typed_name: &b.typed_name,
            sig_path: &b.sig_path,
            initials: &initials,
            ip: &ip,
            ua,
        };
        let d = st.0.sign(&s).map_err(fail)?;
        Ok(
            json!({"ok": true, "id": d.id, "n": d.n, "expires_ms": d.expires_ms, "pdf_sha256": d.pdf_sha256}),
        )
    })())
}

#[derive(Deserialize)]
struct AttestBody {
    dependent: String,
    kind: String,
    value: String,
}

async fn attest(State(st): State<St>, head: HeaderMap, Json(b): Json<AttestBody>) -> Response {
    out((|| {
        let who = gate(&st, &head, None)?;
        if !st.1.may_sign(&who, &b.dependent) {
            return Err((StatusCode::FORBIDDEN, "not_guardian"));
        }
        let id =
            st.0.attest(&who, &b.dependent, &b.kind, &b.value)
                .map_err(fail)?;
        Ok(json!({"ok": true, "id": id}))
    })())
}
