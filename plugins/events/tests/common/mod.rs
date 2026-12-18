//! Shared test rig: an in-memory store with the events migration applied, a fixed
//! clock, an audit sink that records actions and a header-driven fake host
//! (`x-who: <id>`; perms per id). "Nocturne" fixtures.
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{HeaderMap, Request};
use http_body_util::BodyExt;
use lilith_plugin_events::{routes, Events, Host, Input, Kind, Site, Status};
use lilith_store::{AuditSink, PluginStore, Store};
use tower::ServiceExt;

/// 2027-01-15T12:00:00Z.
pub const NOW: i64 = 1_800_000_000_000 - 1_800_000_000_000 % 86_400_000 + 43_200_000;
pub const HOUR: i64 = 3_600_000;

pub struct Fake(pub HashMap<String, Vec<String>>);

impl Host for Fake {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        head.get("x-who")?.to_str().ok().map(str::to_string)
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        self.0
            .get(member)
            .is_some_and(|p| p.iter().any(|x| x == perm))
    }
    /// Renders every poster as an empty body (the real renderer lives in the host).
    fn poster(&self, _: &std::collections::BTreeMap<String, String>, _: &str) -> Option<Vec<u8>> {
        Some(Vec::new())
    }
}

pub struct Rig {
    pub svc: Events,
    pub clock: Arc<AtomicI64>,
    pub actions: Arc<Mutex<Vec<String>>>,
}

pub fn rig(name: &str) -> Rig {
    let store = Store::memory(name).unwrap();
    let body: String = include_str!("../../migrations/0001_init.sql")
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    store
        .write(|c| {
            for stmt in body.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                c.execute(stmt, [])?;
            }
            Ok(())
        })
        .unwrap();
    let actions = Arc::new(Mutex::new(Vec::new()));
    let seen = actions.clone();
    let sink: AuditSink = Arc::new(move |_, e| {
        seen.lock().unwrap().push(e.action.clone());
        Ok(())
    });
    let clock = Arc::new(AtomicI64::new(NOW));
    let t = clock.clone();
    let handle = PluginStore::new(store, "events_").unwrap().with_audit(sink);
    let svc = Events::new(handle, Arc::new(move || t.load(Ordering::SeqCst)));
    Rig {
        svc,
        clock,
        actions,
    }
}

/// A public, announced Nocturne gig `at` in `tz`.
pub fn gig(title: &str, at: i64, tz: &str) -> Input {
    Input {
        title: title.into(),
        kind: Kind::Gig,
        starts_at: at,
        ends_at: None,
        tz: tz.into(),
        venue_id: None,
        city: "Nocturne City".into(),
        ticket_url: "https://tickets.example/nocturne".into(),
        flyer_media_id: String::new(),
        status: Status::Announced,
        public: true,
        notes_private: "load-in via the alley; fee 900".into(),
    }
}

/// Staff: "ed" holds events.edit, "boss" both perms, "nobody" none.
pub fn host() -> Arc<dyn Host> {
    let p = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    Arc::new(Fake(HashMap::from([
        ("ed".into(), p(&["events.edit"])),
        ("boss".into(), p(&["events.edit", "events.manage"])),
        ("nobody".into(), p(&[])),
    ])))
}

/// Send one request to the wired router: (status, body text).
pub async fn send(
    svc: &Events,
    method: &str,
    path: &str,
    who: Option<&str>,
    json: Option<String>,
) -> (u16, String) {
    let site = Site {
        host: "nocturne.example".into(),
        name: "Nocturne".into(),
    };
    let app = routes::router(svc.clone(), host(), site);
    let mut req = Request::builder().method(method).uri(path);
    if let Some(w) = who {
        req = req.header("x-who", w);
    }
    let body = match json {
        Some(j) => {
            req = req.header("content-type", "application/json");
            Body::from(j)
        }
        None => Body::empty(),
    };
    let res = app.oneshot(req.body(body).unwrap()).await.unwrap();
    let code = res.status().as_u16();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (code, String::from_utf8_lossy(&bytes).into_owned())
}
