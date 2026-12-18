//! `/api/admin/*` for the admin panel (`waivers.manage`): documents with versions and
//! drafts, a new draft, publish a draft (fresh step-up), the signed list and its PDFs;
//! plus the per-document attestation setting.

use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::admin_list::Expiring;
use crate::attest_cfg::AttestCfg;
use crate::model::Expiry;
use crate::routes::{fail, gate, gate_stepped, out, St, MANAGE};

/// R1: `waivers.manage` is checked in a route_layer before any extractor reads the body or
/// query (a member gets 403, never a 400/422 naming fields); the PDF route sits outside it,
/// its signer may fetch it. The handlers still gate.
pub(crate) fn router(st: &St) -> Router<St> {
    Router::new()
        .route("/api/admin/docs", get(docs))
        .route("/api/admin/docs/{id}/versions", post(draft))
        .route("/api/admin/docs/{id}/versions/{n}/publish", post(publish))
        .route("/api/admin/signatures", get(signed))
        .route_layer(from_fn_with_state(st.clone(), manage_first))
        .route(
            "/api/admin/signatures/{id}/pdf",
            get(crate::routes_pdf::pdf),
        )
}

async fn manage_first(State(st): State<St>, req: Request, next: Next) -> Response {
    match gate(&st, req.headers(), Some(MANAGE)) {
        Ok(_) => next.run(req).await,
        Err(e) => out(Err(e)),
    }
}

async fn docs(State(st): State<St>, head: HeaderMap) -> Response {
    out((|| {
        gate(&st, &head, Some(MANAGE))?;
        Ok(json!({"docs": st.0.admin_docs().map_err(fail)?}))
    })())
}

#[derive(Deserialize)]
struct Draft {
    body_md: String,
    valid_days: Option<i64>,
    /// `YYYY-MM-DD`: valid through the end of that UTC day.
    season_end: Option<String>,
}

async fn draft(
    State(st): State<St>,
    head: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<Draft>,
) -> Response {
    out((|| {
        let who = gate(&st, &head, Some(MANAGE))?;
        let end = b.season_end.as_deref().map(crate::day::end_of);
        let expiry = match (b.valid_days, end) {
            (Some(d), None) => Expiry::Days(d),
            (None, Some(Some(e))) => Expiry::SeasonEnd(e),
            _ => return Err((StatusCode::UNPROCESSABLE_ENTITY, "bad_expiry")),
        };
        let n = st.0.draft(&who, &id, &b.body_md, expiry).map_err(fail)?;
        Ok(json!({"ok": true, "n": n}))
    })())
}

async fn publish(
    State(st): State<St>,
    head: HeaderMap,
    Path((id, n)): Path<(String, i64)>,
) -> Response {
    out((|| {
        let who = gate_stepped(&st, &head, MANAGE)?;
        st.0.publish_draft(&who, &id, n).map_err(fail)?;
        Ok(json!({"ok": true}))
    })())
}

#[derive(Deserialize)]
struct SignedQ {
    doc: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    expiry: String,
}

async fn signed(State(st): State<St>, head: HeaderMap, Query(q): Query<SignedQ>) -> Response {
    out((|| {
        gate(&st, &head, Some(MANAGE))?;
        let exp = match q.expiry.as_str() {
            "soon" => Expiring::Soon,
            "expired" => Expiring::Expired,
            _ => Expiring::All,
        };
        let rows = st.0.signed_rows(&q.doc, &q.q, exp).map_err(fail)?;
        Ok(json!({"rows": rows}))
    })())
}

/// `PUT /api/docs/{slug}/attest`: what the signing step asks to attest.
pub(crate) async fn attest_cfg(
    State(st): State<St>,
    head: HeaderMap,
    Path(slug): Path<String>,
    Json(b): Json<AttestCfg>,
) -> Response {
    out((|| {
        let who = gate(&st, &head, Some(MANAGE))?;
        st.0.set_attest_cfg(&who, &slug, &b).map_err(fail)?;
        Ok(json!({"ok": true}))
    })())
}
