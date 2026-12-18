//! DS-61 shared rig for the roadmap voting tests: JSON calls, users, a seeded board.

use crate::rig;
use lilith_auth::rbac;
use lilithd::audit::ChainHook;
use serde_json::Value;

pub async fn call(
    r: &rig::Rig,
    m: &str,
    url: &str,
    who: Option<&rig::Who>,
    body: Option<&str>,
) -> (u16, Value) {
    let (code, _, text) = r.call(m, url, who, true, body).await;
    (code, serde_json::from_str(&text).unwrap_or(Value::Null))
}

pub fn user(r: &rig::Rig, owner: &rig::Who, role: &str, name: &str) -> rig::Who {
    let st = &r.booted.state;
    let id = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, name, role)
    });
    r.who(id.unwrap())
}

/// A booted product with roadmap on, its owner, one public and one private item.
pub fn setup() -> (rig::Rig, rig::Who, String, String) {
    let r = rig::rig();
    r.booted.state.plugins.enable("roadmap").unwrap();
    let owner = r.owner();
    let b = lilithd::wire::roadmap::board(&r.booted.state.store);
    let who = owner.user.to_string();
    let open = b
        .request("Nocturne offline queue", "keep the set", &who)
        .unwrap();
    let shut = b.request("Nocturne staff notes", "private", &who).unwrap();
    b.set_public(&open, true).unwrap();
    (r, owner, open, shut)
}

pub fn vote_url(id: &str) -> String {
    format!("/admin/api/roadmap/items/{id}/vote")
}
