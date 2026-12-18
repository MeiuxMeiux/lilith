//! Agent tokens (A2-08) for the owner: `GET/POST /admin/api/agents` and
//! `DELETE /admin/api/agents/{id}`. A human cookie session only (any `Authorization`
//! credential, so every agent token, is 403); writes ask CSRF (403) and a fresh step-up
//! (401 + StepUp hint). `lilith_auth::agent` checks `agents.manage` live and that the
//! minter holds every scope. The token is answered once (no-store); the list and the
//! audit chain carry metadata only.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{header, request::Parts, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get};
use axum::{Json, Router};
use lilith_auth::agent::{self, Agents, Error, Scope, TokenInfo};
use lilith_auth::session::http::{CsrfGuard, RequireSession, RequireStepUp};
use lilith_auth::webauthn::SystemClock;
use lilith_store::{Conn, Ulid};
use serde_json::{json, Value};

use crate::state::{err, internal, AppState};

/// The routes, for [`crate::perms::ROUTES`]' chain.
pub const AGENT_ROUTES: &str = "\
GET /admin/api/agents session:agents.manage (token metadata, never a secret)
POST /admin/api/agents session:agents.manage, CSRF + step-up, token shown once
DELETE /admin/api/agents/{id} session:agents.manage, CSRF + step-up";

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/api/agents", get(list).post(mint))
        .route("/admin/api/agents/{id}", delete(revoke))
}

/// Refuses any request carrying an `Authorization` credential: tokens never mint tokens.
#[derive(Debug)]
pub struct Human;

impl<S: Send + Sync> axum::extract::FromRequestParts<S> for Human {
    type Rejection = Response;
    async fn from_request_parts(p: &mut Parts, _: &S) -> Result<Self, Response> {
        match p.headers.contains_key(header::AUTHORIZATION) {
            true => Err(err(StatusCode::FORBIDDEN, "human_session_required")),
            false => Ok(Self),
        }
    }
}

/// Mint, revoke and use events on the kernel audit chain (no token material).
struct Chain;

impl agent::AuditHook for Chain {
    fn record(&self, c: &Conn<'_>, e: &agent::Event) -> lilith_store::Result<()> {
        let kind = match e {
            agent::Event::Minted { .. } => "minted",
            agent::Event::Revoked { .. } => "revoked",
            agent::Event::Used { .. } => "used",
        };
        let data = json!({ "event": format!("{e:?}") }).to_string();
        crate::audit::append_on(c, "agent", &format!("agent.{kind}"), "agent_tokens", &data)
    }
}

fn agents() -> Agents {
    Agents::new(Arc::new(SystemClock))
}

fn refusal(e: Error) -> Response {
    match e {
        Error::Forbidden(_) => err(StatusCode::FORBIDDEN, "forbidden"),
        Error::StepUp => err(StatusCode::UNAUTHORIZED, "step_up_required"),
        Error::ForbiddenScope(_) => err(StatusCode::BAD_REQUEST, "forbidden_scope"),
        Error::UnknownScope(_) => err(StatusCode::BAD_REQUEST, "unknown_scope"),
        Error::NoScopes => err(StatusCode::BAD_REQUEST, "no_scopes"),
        Error::BadLabel => err(StatusCode::BAD_REQUEST, "bad_label"),
        Error::BadTtl => err(StatusCode::BAD_REQUEST, "bad_days"),
        Error::UnknownToken => err(StatusCode::NOT_FOUND, "unknown_token"),
        e => internal(e),
    }
}

fn row(t: &TokenInfo) -> Value {
    let scopes: Vec<&str> = t.scopes.iter().map(|s| s.perm()).collect();
    json!({"id": t.id.to_string(), "prefix": t.prefix, "label": t.label, "scopes": scopes,
        "created_by": t.created_by.to_string(), "expires_ms": t.expires_ms,
        "last_used_ms": t.last_used_ms, "revoked_ms": t.revoked_ms})
}

async fn list(State(st): State<AppState>, _: Human, RequireSession(s): RequireSession) -> Response {
    match agents().list(&st.store, s.user) {
        Ok(v) => Json(json!({ "tokens": v.iter().map(row).collect::<Vec<_>>() })).into_response(),
        Err(e) => refusal(e),
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct MintBody {
    label: String,
    scopes: Vec<String>,
    days: i64,
}

async fn mint(
    State(st): State<AppState>,
    _: Human,
    RequireStepUp(s): RequireStepUp,
    _: CsrfGuard,
    Json(b): Json<MintBody>,
) -> Response {
    let scopes: Result<Vec<Scope>, Error> = b.scopes.iter().map(|n| Scope::parse(n)).collect();
    let scopes = match scopes {
        Ok(v) => v,
        Err(e) => return refusal(e),
    };
    let ttl = b.days.saturating_mul(DAY_MS);
    match agents().mint(&st.store, &Chain, &s, &b.label, &scopes, ttl) {
        Ok(m) => {
            let body =
                json!({"id": m.id.to_string(), "token": m.token, "expires_ms": m.expires_ms});
            let mut r = (StatusCode::CREATED, Json(body)).into_response();
            let h = r.headers_mut();
            h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            h.insert(
                header::REFERRER_POLICY,
                HeaderValue::from_static("no-referrer"),
            );
            r
        }
        Err(e) => refusal(e),
    }
}

async fn revoke(
    State(st): State<AppState>,
    _: Human,
    RequireStepUp(s): RequireStepUp,
    _: CsrfGuard,
    Path(id): Path<String>,
) -> Response {
    let Ok(id) = id.parse::<Ulid>() else {
        return err(StatusCode::NOT_FOUND, "unknown_token");
    };
    match agents().revoke(&st.store, &Chain, s.user, id) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => refusal(e),
    }
}
