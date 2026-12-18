//! Staff and admin routes: verify attestations (`waivers.verify`); documents, versions,
//! the latest-only setting and the chain check (`waivers.manage`); signed-copy PDFs.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::model::Expiry;
use crate::routes::{fail, gate, gate_stepped, out, St, MANAGE, VERIFY};

pub(crate) fn router() -> Router<St> {
    Router::new()
        .route("/api/attestations/{id}/verify", post(verify))
        .route("/api/docs", post(create))
        .route("/api/docs/{slug}/versions", post(publish))
        .route("/api/docs/{slug}/setting", put(setting))
        .route(
            "/api/docs/{slug}/attest",
            put(crate::routes_admin::attest_cfg),
        )
        .route("/api/chain", get(chain))
        .route("/api/signatures/{id}/revoke", post(revoke))
        .route("/api/signatures/{id}/pdf", get(crate::routes_pdf::pdf))
}

async fn verify(State(st): State<St>, head: HeaderMap, Path(id): Path<String>) -> Response {
    out((|| {
        let who = gate(&st, &head, Some(VERIFY))?;
        st.0.verify(&who, &id).map_err(fail)?;
        Ok(json!({"ok": true}))
    })())
}

#[derive(Deserialize)]
struct NewDoc {
    slug: String,
    title: String,
    #[serde(default = "yes")]
    require_latest: bool,
}

fn yes() -> bool {
    true
}

async fn create(State(st): State<St>, head: HeaderMap, Json(b): Json<NewDoc>) -> Response {
    out((|| {
        let who = gate(&st, &head, Some(MANAGE))?;
        let id =
            st.0.create_doc(&who, &b.slug, &b.title, b.require_latest)
                .map_err(fail)?;
        Ok(json!({"ok": true, "id": id}))
    })())
}

#[derive(Deserialize)]
struct NewVersion {
    body_md: String,
    valid_days: Option<i64>,
    season_end_ms: Option<i64>,
}

async fn publish(
    State(st): State<St>,
    head: HeaderMap,
    Path(slug): Path<String>,
    Json(b): Json<NewVersion>,
) -> Response {
    out((|| {
        let who = gate_stepped(&st, &head, MANAGE)?;
        let expiry = match (b.valid_days, b.season_end_ms) {
            (Some(d), None) => Expiry::Days(d),
            (None, Some(e)) => Expiry::SeasonEnd(e),
            _ => return Err((StatusCode::UNPROCESSABLE_ENTITY, "bad_expiry")),
        };
        let n =
            st.0.publish(&who, &slug, &b.body_md, expiry)
                .map_err(fail)?;
        Ok(json!({"ok": true, "n": n}))
    })())
}

#[derive(Deserialize)]
struct Setting {
    require_latest: bool,
}

async fn setting(
    State(st): State<St>,
    head: HeaderMap,
    Path(slug): Path<String>,
    Json(b): Json<Setting>,
) -> Response {
    out((|| {
        let who = gate(&st, &head, Some(MANAGE))?;
        st.0.set_require_latest(&who, &slug, b.require_latest)
            .map_err(fail)?;
        Ok(json!({"ok": true}))
    })())
}

async fn chain(State(st): State<St>, head: HeaderMap) -> Response {
    out((|| {
        gate(&st, &head, Some(MANAGE))?;
        let broken = st.0.verify_chain().map_err(fail)?;
        Ok(json!({"ok": broken.is_none(), "broken_seq": broken}))
    })())
}

#[derive(Deserialize)]
struct RevokeBody {
    reason: String,
}

async fn revoke(
    State(st): State<St>,
    head: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<RevokeBody>,
) -> Response {
    out((|| {
        let who = gate(&st, &head, None)?;
        let (signer, _, _) = st.0.signature(&id).map_err(fail)?;
        if signer != who && !st.1.can(&who, MANAGE) {
            return Err((StatusCode::FORBIDDEN, "forbidden"));
        }
        st.0.revoke(&who, &id, &b.reason).map_err(fail)?;
        Ok(json!({"ok": true}))
    })())
}
