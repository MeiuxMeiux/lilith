//! A1-08 staff routes (`runs.manage`, checked first by `web::staff_first`): the cancel policy
//! (read, save a draft, publish with a fresh passkey step-up) and the price rules list with
//! on/off for promos, coupons and add-ons (create stays in [`crate::web_money`]).
//! - GET  /api/admin/policy -> Policy; PUT {rules, text} -> Policy (a new unpublished version)
//! - POST /api/admin/policy/publish {version} -> Policy (403 step_up without a fresh step-up)
//! - GET  /api/admin/prices -> {promos, coupons, addons}
//! - PUT  /api/admin/{promos|coupons|addons}/{id}/active {on} -> null

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;

use crate::policy_rules::Rules;
use crate::web::{out, val, St};
use crate::web_admin::admin;

pub(crate) fn router() -> Router<St> {
    Router::new()
        .route("/api/admin/policy", get(policy).put(save))
        .route("/api/admin/policy/publish", post(publish))
        .route("/api/admin/prices", get(prices))
        .route("/api/admin/{kind}/{id}/active", put(active))
}

async fn policy(State(st): State<St>, h: HeaderMap) -> Response {
    out(admin(&st, &h, |_| val(st.0.policy())))
}

#[derive(Deserialize)]
struct Draft {
    rules: Rules,
    text: String,
}

async fn save(State(st): State<St>, h: HeaderMap, Json(d): Json<Draft>) -> Response {
    out(admin(&st, &h, |who| {
        val(st.0.save_policy(&d.rules, &d.text, who))
    }))
}

#[derive(Deserialize)]
struct Pub {
    version: i64,
}

async fn publish(State(st): State<St>, h: HeaderMap, Json(p): Json<Pub>) -> Response {
    out(admin(&st, &h, |who| {
        if !st.1.stepped_up(&h) {
            return Err((StatusCode::FORBIDDEN, "step_up"));
        }
        val(st.0.publish_policy(p.version, who))
    }))
}

async fn prices(State(st): State<St>, h: HeaderMap) -> Response {
    out(admin(&st, &h, |_| val(st.0.prices())))
}

#[derive(Deserialize)]
struct On {
    on: bool,
}

async fn active(
    State(st): State<St>,
    h: HeaderMap,
    Path((kind, id)): Path<(String, String)>,
    Json(b): Json<On>,
) -> Response {
    out(admin(&st, &h, |who| {
        val(st.0.set_price_active(&kind, &id, b.on, who))
    }))
}
