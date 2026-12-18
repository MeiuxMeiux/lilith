//! Admin routes, each behind the host: a live session (401), then the CSRF token and
//! `credits.grant` read live from RBAC (403). Units are not money: no step-up. Each
//! change and its audit row commit in one transaction (rows are only ever appended).
//! - `POST /admin/grant {member, units, reason, expires_at?}`: an admin grant.
//! - `POST /admin/entitlements {member, feature, action: grant|revoke, reason,
//!   expires_at?}`: a new entitlement row; a revoke keeps every earlier row.
//!
//! No route here (or anywhere) raises a cap: caps are settings, read live.

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::json;

use crate::web::{error, failed, St};
use crate::web_gate::{admit, check, commit, MAX_UNITS};
use crate::{positive, sql_int};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grant {
    member: String,
    units: u64,
    reason: String,
    expires_at: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entitle {
    member: String,
    feature: String,
    action: String,
    reason: String,
    expires_at: Option<u64>,
}

async fn grant(State(s): State<St>, req: Request) -> Response {
    let (who, g) = match admit::<Grant>(&s, req).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let h = match check(&s, &g.member, &g.reason, g.expires_at) {
        Ok(h) => h,
        Err(r) => return *r,
    };
    if g.units > MAX_UNITS {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "credits.invalid");
    }
    let vals = || -> crate::Result<_> {
        let exp = g.expires_at.map(sql_int).transpose()?;
        Ok((positive(g.units)?, exp, s.live().now()?))
    };
    let (units, exp, now) = match vals() {
        Ok(v) => v,
        Err(e) => return failed(&e),
    };
    let data = json!({ "units": units, "reason": g.reason, "expires_at": exp }).to_string();
    commit(&s, (&who.id, "credits.grant", h.key(), data), |t| {
        t.execute(
            "INSERT INTO credits_grants (id, holder, kind, units, day, ref, created_ms, expires_ms)
             VALUES (?1, ?2, 'admin', ?3, NULL, ?4, ?5, ?6)",
            (Ulid::new(), h.key(), units, &who.id, now, exp),
        )
        .map(|_| ())
    })
}

async fn entitle(State(s): State<St>, req: Request) -> Response {
    let (who, e) = match admit::<Entitle>(&s, req).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let h = match check(&s, &e.member, &e.reason, e.expires_at) {
        Ok(h) => h,
        Err(r) => return *r,
    };
    let feature_ok = (1..=64).contains(&e.feature.len())
        && e.feature
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    if !feature_ok || !matches!(e.action.as_str(), "grant" | "revoke") {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "credits.invalid");
    }
    let exp = match (e.action.as_str(), e.expires_at.map(sql_int).transpose()) {
        ("grant", Ok(x)) => x,
        (_, Ok(_)) => None,
        (_, Err(err)) => return failed(&err),
    };
    let now = match s.live().now() {
        Ok(n) => n,
        Err(err) => return failed(&err),
    };
    let action = format!("credits.entitlement.{}", e.action);
    let data = json!({ "feature": e.feature, "reason": e.reason, "expires_at": exp }).to_string();
    commit(&s, (&who.id, &action, h.key(), data), |t| {
        t.execute(
            "INSERT INTO credits_entitlements
             (holder, feature, action, source, expires_ms, set_ms, set_by)
             VALUES (?1, ?2, ?3, 'admin', ?4, ?5, ?6)",
            (h.key(), &e.feature, &e.action, exp, now, &who.id),
        )
        .map(|_| ())
    })
}

/// The admin routes.
pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/admin/grant", post(grant))
        .route("/admin/entitlements", post(entitle))
        .with_state(st)
}
