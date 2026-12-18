//! W4-04d moderation routes through `Community::routes` with a fake host Gate: 401
//! signed out, 403 member / no CSRF, 204 per moderator action with one audit row each,
//! hide keeps the row, ban expiry honoured, bad reason 422, queue no-store.
mod act;
#[path = "../common/mod.rs"]
mod common;
mod gate;
mod rules;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use common::moderation::{modrig, ModRig};
use common::say;
use lilith_plugin_community::modweb::RULES_PERM;
use lilith_plugin_community::{Community, Gate, Voter};
use lilith_sdk::Plugin;
use serde_json::Value;
use tower::ServiceExt;

/// A moderator who also holds `community.rules` (an admin).
pub(crate) const BOSS: &str = "member-boss";

/// `x-who: <member>` is the session, `x-csrf: ok` the token; only BOSS has the rules perm.
struct Fake;
impl Gate for Fake {
    fn who(&self, head: &HeaderMap) -> Option<Voter> {
        let id = head.get("x-who")?.to_str().ok()?.to_string();
        let csrf_ok = head.get("x-csrf").is_some_and(|v| v == "ok");
        Some(Voter { id, csrf_ok })
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        perm == RULES_PERM && member == BOSS
    }
}

#[derive(Debug)]
pub(crate) struct Out {
    pub code: StatusCode,
    pub cache: String,
    pub body: Value,
}

pub(crate) fn call(
    p: &Community,
    m: &str,
    uri: &str,
    who: Option<&str>,
    csrf: bool,
    b: &Value,
) -> Out {
    let mut r = Request::builder().method(m).uri(uri);
    if let Some(w) = who {
        r = r.header("x-who", w);
    }
    if csrf {
        r = r.header("x-csrf", "ok");
    }
    let req = r.body(Body::from(b.to_string())).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        let res = p.routes().unwrap().oneshot(req).await.unwrap();
        let code = res.status();
        let cache = res
            .headers()
            .get("cache-control")
            .map_or("", |v| v.to_str().unwrap());
        let cache = cache.to_string();
        let b = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .unwrap();
        let body = serde_json::from_slice(&b).unwrap_or(Value::Null);
        Out { code, cache, body }
    })
}

pub(crate) fn setup(name: &str) -> (ModRig, Community, String) {
    let r = modrig(name);
    r.c.set_comments("docs", true).unwrap();
    let id = say(&r.c, "docs", None, "a Nocturne note");
    r.mods.lock().unwrap().push(BOSS.into());
    let p = Community::new(r.c.clone()).with_gate(Arc::new(Fake));
    (r, p, id)
}
