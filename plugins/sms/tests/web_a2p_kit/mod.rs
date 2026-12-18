//! A2P route kit: the route rig's [`TestHost`] wrapped with an A2P provider (a
//! [`FakeA2p`] or none), an audit sink and the rig's manual clock.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use crate::common::a2p::{brand, campaign};
use crate::web_rig::{call, send, web, TestHost};
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode};
use axum::Router;
use lilith_plugin_sms::*;
use lilith_sdk::Plugin;
use lilith_store::AuditSink;
use serde_json::{json, Value};

pub struct Wrap(Arc<TestHost>, Option<Arc<FakeA2p>>);

impl Host for Wrap {
    fn who(&self, h: &HeaderMap) -> Option<Caller> {
        self.0.who(h)
    }
    fn can(&self, m: &str, p: &str) -> bool {
        self.0.can(m, p)
    }
    fn settings(&self) -> Option<String> {
        self.0.settings()
    }
    fn throttle(&self, r: &Request) -> Result<(), u64> {
        self.0.throttle(r)
    }
    fn hmac_sha256(&self, n: &str, m: &[u8]) -> Option<[u8; 32]> {
        self.0.hmac_sha256(n, m)
    }
    fn base(&self) -> String {
        self.0.base()
    }
    fn provider(&self) -> Arc<dyn SmsProvider> {
        self.0.provider()
    }
    fn budget(&self) -> Arc<dyn Budget> {
        self.0.budget()
    }
    fn sealer(&self) -> Arc<dyn Sealer> {
        self.0.sealer()
    }
    fn a2p_provider(&self) -> Option<Arc<dyn A2pProvider>> {
        self.1.clone().map(|f| f as Arc<dyn A2pProvider>)
    }
}

pub struct Kit {
    pub host: Arc<TestHost>,
    pub fake: Option<Arc<FakeA2p>>,
    pub app: Router,
    pub audit: Arc<Mutex<Vec<String>>>,
}

pub fn kit(fake: Option<FakeA2p>) -> Kit {
    let host = web().host;
    let fake = fake.map(Arc::new);
    let audit: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink = audit.clone();
    let f: AuditSink = Arc::new(move |_, e| {
        sink.lock().unwrap().push(e.action.clone());
        Ok(())
    });
    let wrap = Arc::new(Wrap(host.clone(), fake.clone()));
    let c = host.rig.clock.clone();
    let clock = Arc::new(move || c.load(std::sync::atomic::Ordering::SeqCst));
    let app = SmsWeb::new(host.rig.walled().with_audit(f), wrap)
        .with_clock(clock)
        .routes()
        .unwrap();
    Kit {
        host,
        fake,
        app,
        audit,
    }
}

/// The plan body for `step` from the Nocturne fixtures.
pub fn plan_body(step: &str) -> String {
    json!({ "step": step, "brand": brand(), "campaign": campaign() }).to_string()
}

impl Kit {
    pub async fn go(
        &self,
        m: &str,
        path: &str,
        csrf: bool,
        step: bool,
        body: &str,
    ) -> (StatusCode, Value) {
        send(&self.app, call(m, path, "owner", csrf, step, body)).await
    }
    /// Plan `step` and return its hash.
    pub async fn plan(&self, step: &str) -> String {
        let (c, v) = self
            .go("POST", "/admin/a2p/plan", true, false, &plan_body(step))
            .await;
        assert_eq!(c, StatusCode::OK, "{v}");
        v["plan"]["hash"].as_str().unwrap().to_owned()
    }
    pub async fn hashed(&self, path: &str, hash: &str, step: bool) -> (StatusCode, Value) {
        let b = json!({ "plan_hash": hash }).to_string();
        self.go("POST", path, true, step, &b).await
    }
}
