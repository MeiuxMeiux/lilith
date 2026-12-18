//! Helpers for dantalion_agent.rs (split at the 150-line cap): mint agent tokens, post
//! with a bearer, build ingest items, count archived rows.

use std::sync::Arc;

use axum::body::Body;
use axum::http::Request;
use lilith_auth::agent::{self, Agents, Scope};
use lilith_auth::webauthn::SystemClock;
use lilith_store::Conn;
use serde_json::{json, Value};

use super::rig::{self, Rig};

struct Quiet;
impl agent::AuditHook for Quiet {
    fn record(&self, _c: &Conn<'_>, _e: &agent::Event) -> lilith_store::Result<()> {
        Ok(())
    }
}

/// Mint one token per scope set from one stepped-up owner session.
pub fn mint(r: &Rig, owner: &rig::Who, sets: &[&[Scope]]) -> Vec<String> {
    let st = &r.booted.state;
    let up = r.step_up(owner);
    let session = st.sessions.resolve(&st.store, &up.issued.token).unwrap();
    let agents = Agents::new(Arc::new(SystemClock));
    let one =
        |s: &[Scope]| agents.mint(&st.store, &Quiet, &session, "Nocturne scout", s, 86_400_000);
    sets.iter().map(|s| one(s).unwrap().token).collect()
}

pub async fn post(r: &Rig, url: &str, token: Option<&str>, body: &Value) -> (u16, Value) {
    let mut b = Request::post(url).header("content-type", "application/json");
    if let Some(t) = token {
        b = b.header("authorization", format!("Bearer {t}"));
    }
    let (code, _, text) = r.send(b.body(Body::from(body.to_string())).unwrap()).await;
    (code, serde_json::from_str(&text).unwrap_or(Value::Null))
}

pub fn items(ids: &[&str]) -> Value {
    let one = |id: &&str| {
        json!({"id": id, "kind": "post", "community": "nocturne",
        "title": "Moth swarm", "body": "seen by the scout", "author": "NocturneScout", "created": 1_790_000_100})
    };
    json!({ "items": ids.iter().map(one).collect::<Vec<_>>() })
}

pub fn archived(r: &Rig) -> i64 {
    let q = "SELECT count(*) FROM dantalion_items";
    r.booted
        .state
        .store
        .read(|c| c.one::<(i64,)>(q, []))
        .unwrap()
        .0
}
