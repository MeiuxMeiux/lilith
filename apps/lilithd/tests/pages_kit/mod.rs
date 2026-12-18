//! W7-04a shared test kit for the pages admin API (`mod pages_kit;` in `pages*.rs`).
#![allow(dead_code)]

use lilith_auth::rbac;
use lilithd::audit::ChainHook;
use serde_json::{json, Value};

use super::rig::{rig, Rig, Who};

pub const URL: &str = "/admin/api/pages";

/// A rig with content enabled and a signed-in owner.
pub fn on() -> (Rig, Who) {
    let r = rig();
    let owner = r.owner();
    r.booted.state.plugins.enable("content").unwrap();
    (r, owner)
}

/// A user holding `role` (built-in), or a custom role made from `perms` when given.
pub fn user(r: &Rig, owner: &Who, role: &str, perms: Option<&[&str]>) -> Who {
    let st = &r.booted.state;
    let id = rbac::in_tx(&st.store, |c| {
        if let Some(p) = perms {
            rbac::create_role(c, &ChainHook, owner.user, role, p)?;
        }
        rbac::create_user(c, &ChainHook, owner.user, &format!("Nocturne {role}"), role)
    })
    .unwrap();
    r.who(id)
}

/// `method url` as `w` with CSRF on writes; `(code, JSON or Null)`.
pub async fn go(r: &Rig, w: &Who, method: &str, url: &str, body: Option<Value>) -> (u16, Value) {
    let text = body.map(|b| b.to_string());
    let csrf = method != "GET";
    let (code, _, t) = r.call(method, url, Some(w), csrf, text.as_deref()).await;
    (code, serde_json::from_str(&t).unwrap_or(Value::Null))
}

/// Create a root page; its id.
pub async fn page(r: &Rig, w: &Who, slug: &str) -> String {
    let (code, v) = go(
        r,
        w,
        "POST",
        URL,
        Some(json!({"slug": slug, "title": "Nocturne"})),
    )
    .await;
    assert_eq!(code, 201, "{v}");
    v["id"].as_str().unwrap().to_string()
}

/// Save `blocks` on `id` over `base`; `(code, JSON)`.
pub async fn save(r: &Rig, w: &Who, id: &str, base: i64, blocks: Value) -> (u16, Value) {
    let body = json!({"base_rev": base, "blocks": blocks});
    go(r, w, "PUT", &format!("{URL}/{id}/blocks"), Some(body)).await
}

/// One valid block (a quote holding `text`).
pub fn para(text: &str) -> Value {
    json!({"kind": "quote", "text": text})
}

pub async fn status(r: &Rig, w: &Who, id: &str, to: &str) -> (u16, Value) {
    let url = format!("{URL}/{id}/status");
    go(r, w, "POST", &url, Some(json!({"to": to}))).await
}

/// The public site answer for `path` (no session).
pub async fn public(r: &Rig, path: &str) -> (u16, String) {
    let (code, _, text) = r.call("GET", path, None, false, None).await;
    (code, text)
}

pub fn count(r: &Rig, sql: &str) -> i64 {
    let store = &r.booted.state.store;
    store.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
}
