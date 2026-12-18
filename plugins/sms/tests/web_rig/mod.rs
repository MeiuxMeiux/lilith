//! Route rig: a [`TestHost`] over the library rig (temp store, fake provider, ledger,
//! manual clock). Callers: headers `x-who`, `x-csrf`, `x-step` (`1` = ok); "owner" and
//! "admin" hold `sms.manage`. Webhook secret = in-memory test constant (no vault/egress).
#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use lilith_plugin_sms::{
    sig, Budget, Caller, FakeProvider, Host, Sealer, SmsProvider, SmsWeb, DEFAULT_HOOK_SECRET,
    SIG_HEADER,
};
use lilith_sdk::Plugin;
use lilith_store::AuditSink;
use serde_json::Value;
use tower::ServiceExt;

use crate::common::{rig_with, Rig, ACCOUNT, LABEL, SECRET};

pub const BASE: &str = "https://nocturne.test/p/sms";

/// One audit row `(actor, action, target, detail)`.
pub type Row = (String, String, String, String);

pub struct TestHost {
    pub rig: Rig,
    pub settings: Mutex<Option<String>>,
    pub deny: AtomicBool,
}

impl Host for TestHost {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let h = |k: &str| head.get(k).and_then(|v| v.to_str().ok()).map(str::to_owned);
        Some(Caller {
            id: h("x-who")?,
            csrf_ok: h("x-csrf").as_deref() == Some("1"),
            stepped_up: h("x-step").as_deref() == Some("1"),
        })
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        perm == "sms.manage" && matches!(member, "owner" | "admin")
    }
    fn settings(&self) -> Option<String> {
        self.settings.lock().unwrap().clone()
    }
    fn throttle(&self, _: &Request) -> Result<(), u64> {
        if self.deny.load(Ordering::SeqCst) {
            Err(1500)
        } else {
            Ok(())
        }
    }
    fn hmac_sha256(&self, name: &str, msg: &[u8]) -> Option<[u8; 32]> {
        // In-memory key: only the default secret name is set.
        (name == DEFAULT_HOOK_SECRET).then(|| sig::tag_with(SECRET, msg))?
    }
    fn base(&self) -> String {
        BASE.into()
    }
    fn provider(&self) -> Arc<dyn SmsProvider> {
        self.rig.fake.clone()
    }
    fn budget(&self) -> Arc<dyn Budget> {
        Arc::new(self.rig.ledger.clone())
    }
    fn sealer(&self) -> Arc<dyn Sealer> {
        self.rig.sealer.clone()
    }
}

pub struct Web {
    pub host: Arc<TestHost>,
    pub audit: Arc<Mutex<Vec<Row>>>,
    pub app: Router,
}

/// Routes over a fresh rig with the account pinned in settings.
pub fn web() -> Web {
    let settings = format!(r#"{{"account":"{ACCOUNT}","day_cap":3}}"#);
    let host = Arc::new(TestHost {
        rig: rig_with(FakeProvider::new(ACCOUNT, &[LABEL, "lilith:nocturne:test"])),
        settings: Mutex::new(Some(settings)),
        deny: AtomicBool::new(false),
    });
    let audit: Arc<Mutex<Vec<Row>>> = Arc::default();
    let sink = audit.clone();
    let f: AuditSink = Arc::new(move |_, e| {
        let row = (
            e.actor.clone(),
            e.action.clone(),
            e.target.clone(),
            e.data.clone(),
        );
        sink.lock().unwrap().push(row);
        Ok(())
    });
    let c = host.rig.clock.clone();
    let clock = Arc::new(move || c.load(Ordering::SeqCst));
    let plugin = SmsWeb::new(host.rig.walled().with_audit(f), host.clone()).with_clock(clock);
    let app = plugin.routes().unwrap();
    Web { host, audit, app }
}

/// Status and JSON body (`Null` when not JSON).
pub async fn send(app: &Router, req: Request) -> (StatusCode, Value) {
    let res = app.clone().oneshot(req).await.unwrap();
    let code = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (code, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// A form webhook to `path`, signed with `key` over `sign_params` (None = unsigned).
pub fn hook(path: &str, params: &[(&str, &str)], sig: Option<String>) -> Request {
    let body: String = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(params)
        .finish();
    let mut b = Request::post(path).header("content-type", "application/x-www-form-urlencoded");
    if let Some(s) = sig {
        b = b.header(SIG_HEADER, s);
    }
    b.body(Body::from(body)).unwrap()
}

/// The valid signature for `params` posted to `path`.
pub fn signed(path: &str, params: &[(&str, &str)]) -> String {
    let p: Vec<(String, String)> = params
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    sig::sign(SECRET, &format!("{BASE}{path}"), &p)
}

/// An admin call as `who` with the given CSRF / step-up flags.
pub fn call(method: &str, path: &str, who: &str, csrf: bool, step: bool, body: &str) -> Request {
    let flag = |b: bool| if b { "1" } else { "0" };
    Request::builder()
        .method(method)
        .uri(path)
        .header("x-who", who)
        .header("x-csrf", flag(csrf))
        .header("x-step", flag(step))
        .header("content-type", "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap()
}
