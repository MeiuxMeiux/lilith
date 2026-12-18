//! Google test rig: a replay [`Wire`] over the recorded answers in `tests/google_fx`
//! (routes: method + url -> status + fixture; the last answer of a route repeats), a
//! write-only fake vault, and a connected calendar. Nothing goes out.
#![allow(dead_code)]

use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

use lilith_plugin_calendar::google::{Call, Keep, Wire, ACCESS_NAME, API, GOOGLE_HOSTS};
use lilith_plugin_calendar::{Entry, FetchFail, Span};

#[path = "../common/mod.rs"]
mod common;
pub use common::*;

pub const TOKEN: &str = "https://oauth2.googleapis.com/token";
pub const REDIRECT: &str = "https://nocturne.example/admin/calendar/google";
pub const CLIENT: &str = "nocturne-client.apps.googleusercontent.com";

type Route = (String, String);

#[derive(Default)]
pub struct Fx {
    routes: Mutex<BTreeMap<Route, VecDeque<(u16, &'static str)>>>,
    pub calls: Mutex<Vec<Call>>,
}

impl Fx {
    /// Answer `method url` with `status` and fixture `name` (queued in order).
    pub fn on(&self, method: &str, url: &str, status: u16, name: &'static str) -> &Self {
        let key = (method.to_string(), url.to_string());
        self.routes
            .lock()
            .unwrap()
            .entry(key)
            .or_default()
            .push_back((status, name));
        self
    }
    /// Drop what `method url` answered so far, then answer like [`Fx::on`].
    pub fn only(&self, method: &str, url: &str, status: u16, name: &'static str) -> &Self {
        let key = (method.to_string(), url.to_string());
        self.routes.lock().unwrap().remove(&key);
        self.on(method, url, status, name)
    }
    pub fn count(&self, method: &str, url: &str) -> usize {
        let c = self.calls.lock().unwrap();
        c.iter()
            .filter(|c| c.method == method && c.url == url)
            .count()
    }
    pub fn last(&self) -> Call {
        self.calls.lock().unwrap().last().cloned().unwrap()
    }
}

impl Wire for Fx {
    fn send(&self, call: &Call) -> Result<(u16, Vec<u8>), FetchFail> {
        let host = call.url.split('/').nth(2).unwrap_or_default();
        assert!(GOOGLE_HOSTS.contains(&host), "egress host {host}");
        if call.url.starts_with(API) {
            assert_eq!(
                call.bearer,
                Some(ACCESS_NAME),
                "API calls carry the bearer ref"
            );
        }
        self.calls.lock().unwrap().push(call.clone());
        let key = (call.method.to_string(), call.url.clone());
        let mut routes = self.routes.lock().unwrap();
        let Some(q) = routes.get_mut(&key) else {
            return Err(FetchFail::Network);
        };
        let (status, name) = if q.len() > 1 {
            q.pop_front().unwrap()
        } else {
            q[0]
        };
        let path = format!("{}/tests/google_fx/{name}", env!("CARGO_MANIFEST_DIR"));
        Ok((status, std::fs::read(path).expect("fixture")))
    }
}

/// Write-only vault double: what was put, by name.
#[derive(Default)]
pub struct Vault(pub Mutex<BTreeMap<String, String>>);
impl Keep for Vault {
    fn put(&self, name: &str, value: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(name.into(), value.into());
        Ok(())
    }
}

/// The `state` query parameter of a consent URL.
pub fn state_of(url: &str) -> String {
    let q = url.split_once('?').unwrap().1;
    let p = q.split('&').find_map(|p| p.strip_prefix("state=")).unwrap();
    p.to_string()
}

/// A rig connected through the recorded exchange (primary calendar).
pub fn connected() -> (Rig, Fx, Vault) {
    let r = rig();
    let (fx, v) = (Fx::default(), Vault::default());
    fx.on("POST", TOKEN, 200, "token_exchange.json");
    let s = r.cal.google_begin(CLIENT, REDIRECT, false).unwrap();
    let st = state_of(&s.url);
    r.cal
        .google_finish(&st, Some("4/nocturne-code"), None, &fx, &v)
        .unwrap();
    (r, fx, v)
}

/// The gig used throughout: 2026-11-28 20:00Z to 2026-11-29 01:00Z.
pub fn gig(uid: &str) -> Entry {
    let start = NOW + 7 * DAY + 10 * HOUR;
    Entry {
        uid: uid.into(),
        span: Span::new(start, start + 5 * HOUR).unwrap(),
        summary: "Nocturne: Lantern Hall".into(),
        place: "Lantern Hall".into(),
        contact: "host@nocturne.example".into(),
    }
}

pub fn events_url() -> String {
    format!("{API}/calendars/primary/events")
}
