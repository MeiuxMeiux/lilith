//! Route rig: [`CreditsWeb`] over a temp-file store with a fake host (header-named
//! callers, a permission set, a member set, settings JSON) and a recording audit port
//! that can be told to fail. "Nocturne" members only.
#![allow(dead_code)]

#[path = "../common/mod.rs"]
mod common;

use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{HeaderMap, Request};
use axum::Router;
use http_body_util::BodyExt;
use lilith_plugin_credits::{Caller, CreditsWeb, Host, GRANT_PERM};
use lilith_sdk::Plugin;
use lilith_store::AuditSink;
use tower::ServiceExt;

#[allow(unused_imports)]
pub use common::{quiet, spend, to_midnight, Rig as Lib, NOW};

pub const ADMIN: &str = "nocturne-admin";
pub const MOD: &str = "nocturne-moderator";
pub const ALICE: &str = "nocturne-alice";
pub const BOB: &str = "nocturne-bob";

#[derive(Default)]
pub struct Fake {
    pub settings: Mutex<Option<String>>,
    pub audit: Mutex<Vec<(String, String, String, String)>>,
    pub audit_fails: Mutex<bool>,
}

struct FakeHost(Arc<Fake>);

impl Host for FakeHost {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let id = head.get("x-member")?.to_str().ok()?.to_string();
        let csrf_ok = head.get("x-csrf").is_some();
        Some(Caller { id, csrf_ok })
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        member == ADMIN && perm == GRANT_PERM
    }
    fn is_member(&self, id: &str) -> bool {
        [ADMIN, MOD, ALICE, BOB].contains(&id)
    }
    fn settings(&self) -> Option<String> {
        self.0.settings.lock().unwrap().clone()
    }
}

pub struct Web {
    pub lib: Lib,
    pub fake: Arc<Fake>,
    pub app: Router,
}

/// The routes over a fresh store (daily grant 5 for members unless settings change it).
pub fn web() -> Web {
    let fake = Arc::new(Fake::default());
    *fake.settings.lock().unwrap() = Some(r#"{"daily_member": 5}"#.into());
    let rec = fake.clone();
    let audit: AuditSink = Arc::new(move |_c, e| {
        if *rec.audit_fails.lock().unwrap() {
            return Err(lilith_store::Error::Refused("audit down".into()));
        }
        let ev = (
            e.actor.clone(),
            e.action.clone(),
            e.target.clone(),
            e.data.clone(),
        );
        rec.audit.lock().unwrap().push(ev);
        Ok(())
    });
    let lib = common::rig_with(quiet(), Some(audit));
    let plugin = CreditsWeb::new(lib.credits.clone(), Arc::new(FakeHost(fake.clone())));
    let app = plugin.routes().unwrap();
    Web { lib, fake, app }
}

impl Web {
    /// `method url` as `who` (with the CSRF header when `csrf`) -> (status, JSON).
    pub async fn call(
        &self,
        method: &str,
        url: &str,
        who: Option<&str>,
        csrf: bool,
        body: Option<serde_json::Value>,
    ) -> (u16, serde_json::Value) {
        let mut b = Request::builder().method(method).uri(url);
        if let Some(w) = who {
            b = b.header("x-member", w);
        }
        if csrf {
            b = b.header("x-csrf", "1");
        }
        let body = body.map_or(Body::empty(), |v| Body::from(v.to_string()));
        let res = self
            .app
            .clone()
            .oneshot(b.body(body).unwrap())
            .await
            .unwrap();
        let code = res.status().as_u16();
        if code == 200 {
            let cc = res.headers().get("cache-control").unwrap();
            assert_eq!(cc, "no-store", "{url}");
        }
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let v = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        (code, v)
    }

    pub fn count(&self, q: &str) -> i64 {
        self.lib.store.read(|c| c.one::<(i64,)>(q, [])).unwrap().0
    }
}
