//! Route rig: [`CommerceWeb`] over the temp-file shop with a fake host (header-named
//! callers, CSRF and step-up headers, a role table, settings JSON, a throttle switch,
//! a honeypot bot check) and a recording audit port. "Nocturne" members only.
#![allow(dead_code)]

#[path = "../common/mod.rs"]
pub mod common;

mod host;
pub mod shop;

use std::sync::Arc;

use axum::body::Body;
use axum::http::HeaderMap;
use axum::Router;
use http_body_util::BodyExt;
use lilith_plugin_commerce::CommerceWeb;
use lilith_sdk::Plugin;
use lilith_store::AuditSink;
use serde_json::Value;
use tower::ServiceExt;

pub use common::shop::RATE;
pub use common::Rig;
pub use host::Fake;
use host::FakeHost;

pub const ADMIN: &str = "nocturne-admin";
pub const EDITOR: &str = "nocturne-editor";
pub const SUPPORT: &str = "nocturne-support";
pub const ALICE: &str = "nocturne-alice";
pub const BOB: &str = "nocturne-bob";

pub struct Web {
    pub lib: Rig,
    pub fake: Arc<Fake>,
    pub app: Router,
}

/// The routes over a fresh shop (US standard tax at [`RATE`], flat shipping 600).
pub fn web() -> Web {
    let fake = Arc::new(Fake::default());
    *fake.settings.lock().unwrap() = Some(r#"{"flat_shipping_cents": 600}"#.into());
    let rec = fake.clone();
    let audit: AuditSink = Arc::new(move |_c, e| {
        let ev = (
            e.actor.clone(),
            e.action.clone(),
            e.target.clone(),
            e.data.clone(),
        );
        rec.audit.lock().unwrap().push(ev);
        Ok(())
    });
    let lib = common::rig_with(Some(audit));
    lib.shop.set_tax_rate("standard", "US", RATE).unwrap();
    let host = Arc::new(FakeHost(fake.clone()));
    let app = CommerceWeb::new(lib.shop.clone(), host).routes().unwrap();
    Web { lib, fake, app }
}

/// Who calls and with which proofs; `cookie` is a raw `Cookie` header value.
#[derive(Default, Clone, Copy)]
pub struct As<'a> {
    pub who: Option<&'a str>,
    pub csrf: bool,
    pub step: bool,
    pub cookie: Option<&'a str>,
}

/// A signed-in member with CSRF.
pub fn m(who: &str) -> As<'_> {
    As {
        who: Some(who),
        csrf: true,
        ..As::default()
    }
}

impl Web {
    /// `method url` -> (status, JSON, headers). A body is sent as JSON.
    pub async fn call(
        &self,
        method: &str,
        url: &str,
        a: As<'_>,
        body: Option<Value>,
    ) -> (u16, Value, HeaderMap) {
        let mut b = axum::http::Request::builder().method(method).uri(url);
        if let Some(w) = a.who {
            b = b.header("x-member", w);
        }
        if a.csrf {
            b = b.header("x-csrf", "1");
        }
        if a.step {
            b = b.header("x-stepup", "1");
        }
        if let Some(c) = a.cookie {
            b = b.header("cookie", c);
        }
        if body.is_some() {
            b = b.header("content-type", "application/json");
        }
        let body = body.map_or(Body::empty(), |v| Body::from(v.to_string()));
        let res = self
            .app
            .clone()
            .oneshot(b.body(body).unwrap())
            .await
            .unwrap();
        let code = res.status().as_u16();
        let head = res.headers().clone();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let v = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (code, v, head)
    }

    pub fn count(&self, q: &str) -> i64 {
        self.lib.store.read(|c| c.one::<(i64,)>(q, [])).unwrap().0
    }

    pub fn audits(&self) -> Vec<String> {
        self.fake
            .audit
            .lock()
            .unwrap()
            .iter()
            .map(|e| e.1.clone())
            .collect()
    }
}
