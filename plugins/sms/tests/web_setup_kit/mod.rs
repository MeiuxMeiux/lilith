//! Setup route kit: the route rig's [`TestHost`] wrapped with a setup provider (a
//! [`FakeSetup`] or none), an audit sink, and every JSON body kept for the leak check.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use crate::common::{ACCOUNT, SECRET, TO};
use crate::web_rig::{call, send, web, TestHost};
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode};
use axum::Router;
use lilith_plugin_sms::*;
use lilith_sdk::Plugin;
use lilith_store::AuditSink;
use serde_json::Value;

pub struct Wrap(Arc<TestHost>, Option<Arc<FakeSetup>>);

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
    fn setup_provider(&self) -> Option<Arc<dyn SetupProvider>> {
        self.1.clone().map(|f| f as Arc<dyn SetupProvider>)
    }
}

pub struct Kit {
    pub host: Arc<TestHost>,
    pub fake: Option<Arc<FakeSetup>>,
    pub app: Router,
    pub audit: Arc<Mutex<Vec<String>>>,
    pub bodies: Vec<Value>,
}

pub fn kit(fake: Option<FakeSetup>, funded: bool) -> Kit {
    let host = web().host;
    if funded {
        let sql = "INSERT INTO ledger_caps (scope, period, cap_micros, set_ms, set_by)
                   VALUES ('sms:setup', 'month', 50000000, 0, 'fixture')";
        host.rig.store.write(|t| t.execute(sql, [])).unwrap();
    }
    let fake = fake.map(Arc::new);
    let audit: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink = audit.clone();
    let f: AuditSink = Arc::new(move |_, e| {
        sink.lock()
            .unwrap()
            .push(format!("{} {}", e.action, e.data));
        Ok(())
    });
    let wrap = Arc::new(Wrap(host.clone(), fake.clone()));
    let app = SmsWeb::new(host.rig.walled().with_audit(f), wrap)
        .routes()
        .unwrap();
    Kit {
        host,
        fake,
        app,
        audit,
        bodies: Vec::new(),
    }
}

impl Kit {
    pub async fn go(
        &mut self,
        m: &str,
        path: &str,
        who: &str,
        step: bool,
        body: &str,
    ) -> (StatusCode, Value) {
        let (c, v) = send(&self.app, call(m, path, who, true, step, body)).await;
        self.bodies.push(v.clone());
        (c, v)
    }
    pub async fn hash(&mut self) -> String {
        let (_, v) = self.go("GET", "/admin/setup", "admin", false, "").await;
        v["plan_hash"].as_str().unwrap().to_owned()
    }
    pub async fn approve(&mut self) -> (StatusCode, Value) {
        let b = format!(r#"{{"plan_hash":"{}"}}"#, self.hash().await);
        self.go("POST", "/admin/setup/approve", "owner", true, &b)
            .await
    }
    pub async fn apply(&mut self) -> (StatusCode, Value) {
        self.go("POST", "/admin/setup/apply", "owner", true, "")
            .await
    }
    pub fn rows(&self) -> i64 {
        let q = "SELECT count(*) FROM sms_setup_steps";
        self.host
            .rig
            .store
            .read(|t| t.one::<(i64,)>(q, []).map(|r| r.0))
            .unwrap()
    }
    /// No body holds the account, a full resource id, a number or the webhook key.
    pub fn no_leaks(&self) {
        let ids: Vec<String> = self
            .fake
            .iter()
            .flat_map(|f| f.resources())
            .map(|r| r.id)
            .collect();
        for b in &self.bodies {
            let s = b.to_string();
            let key = String::from_utf8_lossy(SECRET);
            for bad in ids.iter().map(String::as_str).chain([ACCOUNT, TO, &*key]) {
                assert!(!s.contains(bad), "{bad} leaked in {s}");
            }
        }
    }
}
