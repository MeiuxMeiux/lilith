//! DS-61 roadmap voting for signed-in staff and members. Perms are read live per request;
//! CSRF on writes; each write is a kernel audit event `roadmap.<what>`. Roadmap off or not
//! built = 404 `roadmap_off`. Votes are never anonymous; the public board is unchanged.
//! - GET  /admin/api/roadmap/items -> {voting, manage, items: [{id, title, status, public,
//!   tags, votes, mine}]} (`roadmap.vote`; private items only with `roadmap.manage`)
//! - POST /admin/api/roadmap/items/{id}/vote -> {item, votes, mine, cast} (`roadmap.vote`;
//!   409 voting_off, 404 no_item, 429 rate_limited; a second vote is a no-op, cast false)
//! - PUT  /admin/api/roadmap/items/{id}/public {public} (`roadmap.manage`)
//! - GET|PUT /admin/api/roadmap/voting {on} (`roadmap.manage`; owner only by default)

use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::Router;

use crate::state::{err, AppState};

pub const VOTE: &str = "roadmap.vote";
pub const MANAGE: &str = "roadmap.manage";
const ITEMS: &str = "/admin/api/roadmap/items";
const ONE: &str = "/admin/api/roadmap/items/{id}";
const VOTING: &str = "/admin/api/roadmap/voting";

#[cfg(feature = "roadmap")]
#[path = "roadmap_votes_items.rs"]
mod items;

#[cfg(feature = "roadmap")]
#[derive(Clone)]
struct St {
    app: AppState,
    /// Built once so the per-member vote limiter holds across requests.
    board: lilith_plugin_roadmap::Board,
}

fn off() -> Response {
    err(StatusCode::NOT_FOUND, "roadmap_off")
}

/// The voting routes (merged under the session layer).
#[cfg(feature = "roadmap")]
pub fn routes(app: AppState) -> Router {
    let board = super::roadmap::board(&app.store);
    Router::new()
        .route(ITEMS, get(items::list))
        .route(&format!("{ONE}/vote"), post(items::vote))
        .route(&format!("{ONE}/public"), put(items::public))
        .route(VOTING, get(voting).put(set_voting))
        .with_state(St { app, board })
}

/// Without the feature every path answers 404 `roadmap_off`.
#[cfg(not(feature = "roadmap"))]
pub fn routes(_: AppState) -> Router {
    let stub = || async { off() };
    Router::new()
        .route(ITEMS, get(stub))
        .route(&format!("{ONE}/vote"), post(stub))
        .route(&format!("{ONE}/public"), put(stub))
        .route(VOTING, get(stub).put(stub))
}

#[cfg(feature = "roadmap")]
use self::on::*;

#[cfg(feature = "roadmap")]
mod on {
    use axum::extract::State;
    use axum::http::StatusCode;
    use axum::response::{IntoResponse, Response};
    use axum::Json;
    use lilith_auth::session::http::{CsrfGuard, RequireSession};
    use lilith_store::Ulid;
    use serde_json::{json, Value};

    use super::{off, St, MANAGE};
    use crate::audit::append_on;
    use crate::perms::role_with;
    use crate::state::internal;

    /// `Ok` when roadmap is on and `user` holds `perm` right now; else the response to send.
    pub(super) fn gate(st: &St, user: Ulid, perm: &str) -> Result<(), Box<Response>> {
        if !st.app.plugins.is_enabled("roadmap").unwrap_or(false) {
            return Err(Box::new(off()));
        }
        role_with(&st.app, user, perm).map(|_| ())
    }

    pub(super) fn ok(v: Value) -> Response {
        (StatusCode::OK, Json(v)).into_response()
    }

    /// Append `roadmap.<what>` on `id` with `{detail}`, then answer `body`.
    pub(super) fn audited(
        st: &St,
        user: Ulid,
        what: &str,
        id: &str,
        detail: Value,
        body: Value,
    ) -> Response {
        let (u, action) = (user.to_string(), format!("roadmap.{what}"));
        let data = json!({ "detail": detail }).to_string();
        match st.app.store.write(|c| append_on(c, &u, &action, id, &data)) {
            Ok(_) => ok(body),
            Err(e) => internal(e),
        }
    }

    #[derive(serde::Deserialize)]
    pub(super) struct On {
        on: bool,
    }

    pub(super) async fn voting(
        State(st): State<St>,
        RequireSession(s): RequireSession,
    ) -> Response {
        if let Err(r) = gate(&st, s.user, MANAGE) {
            return *r;
        }
        match st.board.voting() {
            Ok(on) => ok(json!({ "on": on })),
            Err(e) => internal(e),
        }
    }

    pub(super) async fn set_voting(
        State(st): State<St>,
        RequireSession(s): RequireSession,
        _c: CsrfGuard,
        Json(b): Json<On>,
    ) -> Response {
        if let Err(r) = gate(&st, s.user, MANAGE) {
            return *r;
        }
        let on = b.on;
        if let Err(e) = st.board.set_voting(on) {
            return internal(e);
        }
        audited(
            &st,
            s.user,
            "voting",
            "voting",
            json!({ "on": on }),
            json!({ "on": on }),
        )
    }
}
