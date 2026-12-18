//! Route rig: [`IntakeWeb`] over the library rig's temp-file store and hand clock, with a
//! fake host (header-named callers, `intake.manage` for the admin, `intake.read` for support, live settings,
//! a throttle budget, a settable bot verdict, the "Nocturne" price book) and a recording
//! audit port. "Nocturne" members only.
#![allow(dead_code)]

#[path = "../common/mod.rs"]
mod common;
mod http;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::HeaderMap;
use axum::Router;
use lilith_anansi::Verdict;
use lilith_plugin_intake::{AuditFn, Caller, Host, IntakeWeb, MANAGE_PERM, READ_PERM};
use lilith_pricing::{Policy, PriceBook};
use lilith_sdk::Plugin;
use serde_json::Value;

#[allow(unused_imports)]
pub use common::{book, local, policy, request, Rig as Lib, DAY, HOUR, NOW, SETTINGS};

pub use http::{req, send};

pub const ADMIN: &str = "nocturne-admin";
pub const SUPPORT: &str = "nocturne-support";
pub const MEMBER: &str = "nocturne-member";

pub struct Fake {
    pub settings: Arc<Mutex<String>>,
    pub verdict: Mutex<Verdict>,
    /// Requests the throttle still lets through.
    pub budget: Mutex<u32>,
    pub audit: Mutex<Vec<(String, String, String, String)>>,
    pub fields: Mutex<Vec<Vec<(String, String)>>>,
}

pub struct FakeHost(pub Arc<Fake>);

impl Host for FakeHost {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let id = head.get("x-member")?.to_str().ok()?.to_string();
        let csrf_ok = head.get("x-csrf").is_some();
        Some(Caller { id, csrf_ok })
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        (member == ADMIN && perm == MANAGE_PERM) || (member == SUPPORT && perm == READ_PERM)
    }
    fn settings(&self) -> Option<String> {
        Some(self.0.settings.lock().unwrap().clone())
    }
    fn throttle(&self, _req: &Request) -> Result<(), u64> {
        let mut b = self.0.budget.lock().unwrap();
        if *b == 0 {
            return Err(1500);
        }
        *b -= 1;
        Ok(())
    }
    fn bot(&self, _head: &Parts, fields: &[(String, String)]) -> Verdict {
        self.0.fields.lock().unwrap().push(fields.to_vec());
        *self.0.verdict.lock().unwrap()
    }
    fn prices(&self) -> Option<(PriceBook, Policy)> {
        Some((book(), policy()))
    }
}

pub struct Web {
    pub lib: Lib,
    pub fake: Arc<Fake>,
    pub plugin: IntakeWeb,
    pub app: Router,
}

/// The routes over a fresh store: New York hours, two a day, Thanksgiving blocked.
pub fn web() -> Web {
    let lib = common::rig();
    let fake = Arc::new(Fake {
        settings: lib.settings.clone(),
        verdict: Mutex::new(Verdict::Ham),
        budget: Mutex::new(10_000),
        audit: Mutex::new(Vec::new()),
        fields: Mutex::new(Vec::new()),
    });
    let rec = fake.clone();
    let audit: AuditFn = Arc::new(move |_c, actor, action, target, data| {
        let ev = (actor.into(), action.into(), target.into(), data.into());
        rec.audit.lock().unwrap().push(ev);
        Ok(())
    });
    let c = lib.clock.clone();
    let plugin = IntakeWeb::with_clock(
        lib.store.clone(),
        Arc::new(FakeHost(fake.clone())),
        audit,
        Arc::new(move || c.load(Ordering::SeqCst)),
    );
    let app = plugin.routes().unwrap();
    Web {
        lib,
        fake,
        plugin,
        app,
    }
}

impl Web {
    pub async fn call(
        &self,
        method: &str,
        url: &str,
        who: Option<&str>,
        csrf: bool,
        body: Option<Value>,
    ) -> (u16, Value) {
        send(&self.app, req(method, url, who, csrf, body.as_ref())).await
    }

    pub fn count(&self, q: &str) -> i64 {
        self.lib.store.read(|c| c.one::<(i64,)>(q, [])).unwrap().0
    }

    /// A Ham inquiry quoted through the admin route (valid `days`): (id, raw token).
    pub async fn quoted(&self, days: i64) -> (String, String) {
        let id = self.lib.inquiry().to_string();
        let body = serde_json::json!({
            "request": serde_json::to_value(request()).unwrap(), "valid_days": days,
        });
        let url = format!("/admin/inquiries/{id}/quote");
        let (code, v) = self.call("POST", &url, Some(ADMIN), true, Some(body)).await;
        assert_eq!(code, 200, "{v}");
        (id, v["token"].as_str().unwrap().to_string())
    }
}
