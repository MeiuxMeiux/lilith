//! Staff money routes (`runs.manage`): promos, coupons, add-ons, refund tiers, manual
//! mark-paid ([`crate::Runs::mark`]: audited; no amount = the balance due). The reasoned
//! override lives with the board ([`crate::web_board`]). Guardian credits (`runs.book`): the
//! balance and spending it on one's own live seat (booking switch on) ([`crate::Runs::use_credit`]).

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;

use crate::addons::Addon;
use crate::price::Promo;
use crate::web::{gate, out, val, St, BOOK};
use crate::web_admin::admin;

pub(crate) fn router() -> Router<St> {
    Router::new()
        .route("/api/admin/promos", post(promo))
        .route("/api/admin/coupons", post(coupon))
        .route("/api/admin/addons", post(addon))
        .route("/api/admin/refund-tiers", put(tier))
        .route("/api/admin/seats/{id}/paid", post(paid))
        .route("/api/credits", get(credits))
        .route("/api/seats/{id}/credit", post(spend))
}

async fn credits(State(st): State<St>, h: HeaderMap) -> Response {
    out(gate(&st, &h, BOOK).and_then(|g| {
        let list = st.0.credits(&g);
        val(list.map(
            |c| serde_json::json!({"credits": c, "cents": c.iter().map(|x| x.left).sum::<i64>()}),
        ))
    }))
}

/// Spend the guardian's own credits on their live seat: `{spent_cents}` (0 = nothing usable).
async fn spend(State(st): State<St>, h: HeaderMap, Path(id): Path<String>) -> Response {
    out(crate::web_public::writer(&st, &h).and_then(|g| {
        let r = st.0.use_credit(&id, &g, &g);
        val(r.map(|c| serde_json::json!({ "spent_cents": c })))
    }))
}

async fn promo(State(st): State<St>, h: HeaderMap, Json(p): Json<Promo>) -> Response {
    out(admin(&st, &h, |_| val(st.0.add_promo(&p))))
}

#[derive(Deserialize)]
struct Coupon {
    code: String,
    kind: String,
    value: i64,
    max_uses: Option<i64>,
    #[serde(default)]
    stacks: bool,
}

async fn coupon(State(st): State<St>, h: HeaderMap, Json(c): Json<Coupon>) -> Response {
    out(admin(&st, &h, |_| {
        val(st
            .0
            .add_coupon(&c.code, &c.kind, c.value, c.max_uses, c.stacks))
    }))
}

async fn addon(State(st): State<St>, h: HeaderMap, Json(a): Json<Addon>) -> Response {
    out(admin(&st, &h, |_| val(st.0.add_addon(&a))))
}

async fn tier(State(st): State<St>, h: HeaderMap, Json(t): Json<(i64, i64)>) -> Response {
    out(admin(&st, &h, |_| val(st.0.set_refund_tier(t.0, t.1))))
}

#[derive(Deserialize)]
struct Paid {
    method: String,
    #[serde(alias = "amount")]
    cents: Option<i64>,
    #[serde(default)]
    note: String,
}

async fn paid(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(p): Json<Paid>,
) -> Response {
    out(admin(&st, &h, |who| {
        val(st.0.mark(&id, &p.method, p.cents, &p.note, who))
    }))
}
