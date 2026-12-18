//! BETA-REL-01b shared kit (`mod releases_kit;` beside `mod rig;`): releases on, staff by
//! role, JSON calls with CSRF, inbox files, audit rows.
#![allow(dead_code)]

use lilith_auth::rbac;
use lilithd::audit::ChainHook;
use serde_json::Value;

use crate::rig::{self, Rig, Who};

/// A booted product with releases enabled, and its owner (stepped up).
pub fn rig() -> (Rig, Who) {
    let r = rig::rig();
    r.booted.state.plugins.enable("releases").unwrap();
    let owner = r.owner();
    let owner = r.step_up(&owner);
    (r, owner)
}

/// A signed-in user holding `role` (not stepped up).
pub fn user(r: &Rig, owner: &Who, role: &str) -> Who {
    let st = &r.booted.state;
    let name = format!("Nocturne {role}");
    let id = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, &name, role)
    });
    r.who(id.unwrap())
}

/// `method url` as `who` with CSRF and an optional JSON body: (status, JSON or Null).
pub async fn call(r: &Rig, m: &str, url: &str, who: &Who, body: Option<Value>) -> (u16, Value) {
    let text = body.map(|b| b.to_string());
    let (code, _, out) = r.call(m, url, Some(who), true, text.as_deref()).await;
    (code, serde_json::from_str(&out).unwrap_or(Value::Null))
}

/// `<data>/releases/inbox/<name>` holding `bytes`.
pub fn drop_in(r: &Rig, name: &str, bytes: &[u8]) {
    let p = r.dir.path().join("data/releases/inbox").join(name);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

/// A publish body for one linux target read from the inbox at `path`.
pub fn release(version: &str, path: &str) -> Value {
    let t = serde_json::json!([{ "os": "linux", "arch": "x86_64", "path": path }]);
    serde_json::json!({ "channel": "beta", "version": version, "notes": "Nocturne", "targets": t })
}

/// Audit actions recorded so far, oldest first.
pub fn actions(r: &Rig) -> Vec<String> {
    let st = &r.booted.state;
    st.store
        .read(|c| c.all::<(String,)>("SELECT action FROM audit_log ORDER BY seq", ()))
        .unwrap()
        .into_iter()
        .map(|(a,)| a)
        .collect()
}

/// POST `/admin/api/releases/<tail>` as `who` (see [`call`]).
pub async fn post(r: &Rig, tail: &str, who: &Who, body: Option<Value>) -> (u16, Value) {
    call(r, "POST", &format!("/admin/api/releases/{tail}"), who, body).await
}
