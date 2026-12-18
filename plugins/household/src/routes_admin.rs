//! Staff routes: the panel contract in ui/admin/household/src/api.js, plus pickup-code
//! verify (`household.view`), the season setting, purge and the access log (`manage`).

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::middleware::from_fn_with_state;
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::export::day;
use crate::routes::{fail, gate, out, staff_first, St, MANAGE, MEDICAL, VIEW};

/// R1: a staff perm is checked before any extractor reads the body (member: 403, not 422).
pub(crate) fn router(st: &St) -> Router<St> {
    Router::new()
        .route("/api/admin/households", get(households))
        .route("/api/admin/dependents/{id}/medical", post(medical))
        .route("/api/admin/pickups/verify", post(verify))
        .route("/api/admin/settings", put(settings))
        .route("/api/admin/purge", post(purge))
        .route("/api/admin/access", get(access))
        .route_layer(from_fn_with_state(st.clone(), staff_first))
}

#[derive(Deserialize)]
struct Q {
    #[serde(default)]
    q: String,
}

async fn households(State(st): State<St>, head: HeaderMap, Query(q): Query<Q>) -> Response {
    out((|| {
        let who = gate(&st, &head, VIEW)?;
        let host = st.1.clone();
        let rows =
            st.0.households(&who, &q.q, &|g| host.name(g))
                .map_err(fail)?;
        let rows: Vec<Value> = rows
            .into_iter()
            .map(|r| {
                let kids: Vec<Value> = r
                    .kids
                    .iter()
                    .map(|k| {
                        json!({ "id": k.id,
                    "name": k.display_name, "birth_year": k.birth_year,
                    "has_allergy": k.has_allergy, "dietary": k.dietary,
                    "has_notes": k.has_notes, "has_photo": k.has_photo })
                    })
                    .collect();
                json!({ "id": r.guardian, "guardian": r.name, "kids": kids,
                        "contacts": r.contacts, "pickups": r.pickups })
            })
            .collect();
        Ok(json!({ "rows": rows }))
    })())
}

#[derive(Deserialize)]
struct Reason {
    #[serde(default)]
    reason: String,
}

async fn medical(
    State(st): State<St>,
    head: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<Reason>,
) -> Response {
    out((|| {
        let who = gate(&st, &head, MEDICAL)?;
        let (notes, at) = st.0.medical(&who, &id, &b.reason).map_err(fail)?;
        Ok(json!({ "notes": notes, "logged_at": stamp(at) }))
    })())
}

#[derive(Deserialize)]
struct Verify {
    dependent: String,
    code: String,
}

async fn verify(State(st): State<St>, head: HeaderMap, Json(b): Json<Verify>) -> Response {
    out((|| {
        let who = gate(&st, &head, VIEW)?;
        let (id, name) =
            st.0.verify_code(&who, &b.dependent, &b.code)
                .map_err(fail)?;
        Ok(json!({ "ok": true, "pickup": { "id": id, "name": name } }))
    })())
}

#[derive(Deserialize)]
struct Settings {
    season_end_ms: i64,
}

async fn settings(State(st): State<St>, head: HeaderMap, Json(b): Json<Settings>) -> Response {
    out((|| {
        let who = gate(&st, &head, MANAGE)?;
        st.0.set_season_end(&who, b.season_end_ms).map_err(fail)?;
        Ok(json!({ "ok": true }))
    })())
}

async fn purge(State(st): State<St>, head: HeaderMap) -> Response {
    out((|| {
        let who = gate(&st, &head, MANAGE)?;
        let n = st.0.purge(&who).map_err(fail)?;
        Ok(json!({ "ok": true, "purged": n }))
    })())
}

#[derive(Deserialize)]
struct Subject {
    #[serde(default)]
    subject: String,
}

async fn access(State(st): State<St>, head: HeaderMap, Query(q): Query<Subject>) -> Response {
    out((|| {
        gate(&st, &head, MANAGE)?;
        let rows = st.0.access_log(&q.subject, 200).map_err(fail)?;
        Ok(json!({ "rows": rows }))
    })())
}

/// `YYYY-MM-DDTHH:MM:SSZ` for a ms instant.
pub(crate) fn stamp(ms: i64) -> String {
    let s = ms.div_euclid(1000).rem_euclid(86_400);
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        day(ms),
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}
