//! The fake host behind the route rig: header-named callers, a role table, settings,
//! a throttle switch, a honeypot bot check and counted guest tokens.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::HeaderMap;
use lilith_plugin_commerce::{Bot, Caller, Host, CATALOG_PERM, FINANCE_PERM, FULFIL_PERM};

use super::{ADMIN, EDITOR};

#[derive(Default)]
pub struct Fake {
    pub settings: Mutex<Option<String>>,
    pub audit: Mutex<Vec<(String, String, String, String)>>,
    pub limited: AtomicBool,
    pub tokens: AtomicU64,
}

pub struct FakeHost(pub Arc<Fake>);

impl Host for FakeHost {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let id = head.get("x-member")?.to_str().ok()?.to_string();
        let csrf_ok = head.get("x-csrf").is_some();
        let stepped_up = head.get("x-stepup").is_some();
        Some(Caller {
            id,
            csrf_ok,
            stepped_up,
        })
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        match member {
            ADMIN => [CATALOG_PERM, FULFIL_PERM, FINANCE_PERM].contains(&perm),
            EDITOR => perm == CATALOG_PERM,
            _ => false,
        }
    }
    fn settings(&self) -> Option<String> {
        self.0.settings.lock().unwrap().clone()
    }
    fn throttle(&self, _req: &Request) -> Result<(), u64> {
        match self.0.limited.load(Ordering::SeqCst) {
            true => Err(1500),
            false => Ok(()),
        }
    }
    fn form(&self) -> Vec<(String, String)> {
        vec![("_t".into(), "t0".into()), ("_n".into(), "n0".into())]
    }
    fn bot(&self, _head: &Parts, fields: &[(String, String)]) -> Bot {
        let trap = fields.iter().any(|(k, v)| k == "website" && !v.is_empty());
        if trap {
            Bot::Refuse
        } else {
            Bot::Pass
        }
    }
    fn token(&self) -> Option<String> {
        let n = self.0.tokens.fetch_add(1, Ordering::SeqCst);
        Some(format!("guest{n:0>40}"))
    }
}
