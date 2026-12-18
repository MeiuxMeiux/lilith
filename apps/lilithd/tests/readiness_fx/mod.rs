//! Shared rig for the DD-14 readiness tests: the routes under the real session layer
//! (mounted on their own: lib.rs is not ours), a JSON caller and an audit counter.
#![allow(dead_code)] // each test file uses a subset

use axum::middleware::from_fn_with_state;
use axum::Router;
use lilith_auth::session::http::{layer, SessionState};
use lilithd::wire::readiness as rd;
use serde_json::Value;

use crate::rig;

pub fn mount(r: &mut rig::Rig) {
    let st = r.booted.state.clone();
    let s = SessionState {
        store: st.store.clone(),
        sessions: st.sessions.clone(),
    };
    r.app = Router::new()
        .merge(rd::routes(st))
        .layer(from_fn_with_state(s, layer));
}

pub async fn call(
    r: &rig::Rig,
    m: &str,
    url: &str,
    who: &rig::Who,
    b: Option<&str>,
) -> (u16, Value) {
    let (code, _, text) = r.call(m, url, Some(who), true, b).await;
    (code, serde_json::from_str(&text).unwrap_or(Value::Null))
}

pub fn audits(r: &rig::Rig, action: &str) -> i64 {
    let q = "SELECT count(*) FROM audit_log WHERE action = ?1";
    r.booted
        .state
        .store
        .read(|c| c.one::<(i64,)>(q, [action]))
        .unwrap()
        .0
}

/// A signed-in admin: has `settings.edit` but is not the owner.
pub fn admin(r: &rig::Rig, owner: &rig::Who) -> rig::Who {
    let st = &r.booted.state;
    let user = lilith_auth::rbac::in_tx(&st.store, |c| {
        lilith_auth::rbac::create_user(
            c,
            &lilithd::audit::ChainHook,
            owner.user,
            "Nocturne Admin",
            "admin",
        )
    })
    .unwrap();
    r.who(user)
}
