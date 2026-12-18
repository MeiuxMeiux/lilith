//! `/admin/boxes/*` routes (the contract in ui/admin/mail/src/boxes.js). Each becomes an
//! admin [`Op`] and goes through the same host runner as every admin call, so session,
//! CSRF on writes and live RBAC are checked before [`super::api::run`].

use axum::extract::{Path, RawQuery, Request, State};
use axum::routing::{get, post};
use axum::Router;

use crate::admin::route::{go, int, St};
use crate::admin::Op;

/// The mailbox routes, merged into the admin router before its state is set.
pub(crate) fn routes() -> Router<St> {
    Router::new()
        .route(
            "/admin/boxes/addresses",
            get(|s, req| go(s, Op::BoxAddresses, req))
                .post(|s, req| go(s, Op::BoxAddressCreate, req)),
        )
        .route(
            "/admin/boxes/addresses/{id}",
            post(|s: State<St>, Path(id): Path<i64>, req| go(s, Op::BoxAddressUpdate(id), req)),
        )
        .route(
            "/admin/boxes/addresses/{id}/forwards",
            post(|s: State<St>, Path(id): Path<i64>, req| go(s, Op::BoxForwardAdd(id), req)),
        )
        .route(
            "/admin/boxes/threads",
            get(|s: State<St>, RawQuery(q): RawQuery, req: Request| {
                let (address, before) = (int(q.as_deref(), "address"), int(q.as_deref(), "before"));
                go(s, Op::BoxThreads { address, before }, req)
            }),
        )
        .route(
            "/admin/boxes/threads/{id}",
            get(|s: State<St>, Path(id): Path<i64>, req| go(s, Op::BoxThread(id), req)),
        )
        .route(
            "/admin/boxes/threads/{id}/reply",
            post(|s: State<St>, Path(id): Path<i64>, req| go(s, Op::BoxReply(id), req)),
        )
        .route(
            "/admin/boxes/compose",
            post(|s, req| go(s, Op::BoxCompose, req)),
        )
}
