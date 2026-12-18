//! DS-20 contact test kit: the web rig's fake host plus a recording mailbox port.
#![allow(dead_code)]

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use crate::web_rig::{web, FakeHost, Web};
use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::HeaderMap;
use axum::Router;
use lilith_anansi::Verdict;
use lilith_plugin_intake::{AuditFn, Caller, Contact, Host, IntakeWeb};
use lilith_pricing::{Policy, PriceBook};
use lilith_sdk::Plugin;
use serde_json::json;

/// The rig's fake host plus a recording mailbox port.
pub struct Boxed(pub FakeHost, pub Arc<Mutex<Vec<Contact>>>);

impl Host for Boxed {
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
    fn bot(&self, h: &Parts, f: &[(String, String)]) -> Verdict {
        self.0.bot(h, f)
    }
    fn prices(&self) -> Option<(PriceBook, Policy)> {
        self.0.prices()
    }
    fn deliver(&self, c: &Contact) -> Result<(), String> {
        self.1.lock().unwrap().push(c.clone());
        Ok(())
    }
}

pub fn rig() -> (Web, Router, Arc<Mutex<Vec<Contact>>>) {
    let w = web();
    let got = Arc::new(Mutex::new(Vec::new()));
    let audit: AuditFn = Arc::new(|_, _, _, _, _| Ok(()));
    let c = w.lib.clock.clone();
    let host = Boxed(FakeHost(w.fake.clone()), got.clone());
    let clock = Arc::new(move || c.load(Ordering::SeqCst));
    let p = IntakeWeb::with_clock(w.lib.store.clone(), Arc::new(host), audit, clock);
    (w, p.routes().unwrap(), got)
}

pub fn json_post(v: serde_json::Value) -> Request {
    let b = Request::builder().method("POST").uri("/contact");
    let b = b.header("content-type", "application/json");
    b.body(Body::from(v.to_string())).unwrap()
}

pub fn good() -> serde_json::Value {
    json!({"name": "Ada Nocturne", "email": "Ada@Nocturne.test", "subject": "Hi\r\nBcc: x@y.z",
        "message": "A party on the 9th?", "box": "booking", "website": ""})
}

pub const KEPT: &str = "SELECT COUNT(*) FROM intake_inquiries WHERE source = 'site:contact'";
