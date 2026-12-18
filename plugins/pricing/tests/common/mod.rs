//! Test rig: a temp-file store migrated through lilith-store's runner, a fake host
//! (`x-test-user` / `x-test-csrf` headers, a grant set, a counting throttle, a fixed
//! clock), a walled `pricing_` handle whose audit sink records events, and the Nocturne fixtures from W5-01a.
#![allow(dead_code)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::Request;
use axum::http::HeaderMap;
use axum::Router;
use http_body_util::BodyExt;
use lilith_plugin_pricing::{Books, Caller, Host, Pricing};
use lilith_sdk::Plugin;
use lilith_store::migrate::{self, Migration};
use lilith_store::{AuditSink, PluginStore, Store};
use serde_json::{json, Value};
use tower::ServiceExt;

pub const NOW: i64 = 1_795_219_200_000;
const FIX: &str = "../../crates/lilith-pricing/tests/fixtures";

pub fn fixture(name: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(FIX)
        .join(name);
    std::fs::read_to_string(p).unwrap()
}

/// Book + policy, with NIGHT25 already expired.
pub fn doc() -> Value {
    let book: Value = serde_json::from_str(&fixture("nocturne_book.json")).unwrap();
    let policy: Value = serde_json::from_str(&fixture("nocturne_policy.json")).unwrap();
    json!({ "book": book, "policy": policy, "expires": { "NIGHT25": NOW - 1, "NIGHT10": NOW + 1 } })
}

pub struct FakeHost {
    pub editors: Vec<String>,
    pub burst: u32,
    pub used: AtomicU32,
}

impl Host for FakeHost {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let id = head.get("x-test-user")?.to_str().ok()?.to_string();
        let csrf_ok = head.get("x-test-csrf").is_some();
        Some(Caller { id, csrf_ok })
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        perm == "pricing.edit" && self.editors.iter().any(|e| e == member)
    }
    fn throttle(&self, _: &Request) -> Result<(), u64> {
        match self.used.fetch_add(1, Ordering::SeqCst) < self.burst {
            true => Ok(()),
            false => Err(2500),
        }
    }
    fn now_ms(&self) -> i64 {
        NOW
    }
}

/// The host-built handle: `store` walled to `pricing_`, no audit sink.
pub fn walled(store: &Store) -> PluginStore {
    PluginStore::new(store.clone(), "pricing_").unwrap()
}

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub books: Books,
    pub audit: Arc<Mutex<Vec<String>>>,
    pub app: Router,
}

pub fn rig(burst: u32) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("pricing.sqlite3");
    let ms: Vec<Migration> = Pricing::default()
        .migrations()
        .iter()
        .map(|m| Migration::new("pricing", m.version, m.sql).unwrap())
        .collect();
    migrate::run(&db, &ms).unwrap();
    let store = Store::open(&db).unwrap();
    let audit = Arc::new(Mutex::new(Vec::new()));
    let log = audit.clone();
    let sink: AuditSink = Arc::new(move |_, e| {
        let line = format!("{} {} {}", e.actor, e.action, e.target);
        log.lock().unwrap().push(line);
        Ok(())
    });
    let books = Books::new(walled(&store).with_audit(sink));
    let host = FakeHost {
        editors: vec!["nocturne-admin".into()],
        burst,
        used: AtomicU32::new(0),
    };
    let app = Pricing::new(books.clone(), Arc::new(host))
        .routes()
        .unwrap();
    Rig {
        dir,
        store,
        books,
        audit,
        app,
    }
}

impl Rig {
    pub fn rows(&self) -> i64 {
        let q = "SELECT COUNT(*) FROM pricing_books";
        self.store.read(|c| c.one::<(i64,)>(q, [])).unwrap().0
    }

    /// `method url` with optional (user, csrf) and body: (status, headers, body text).
    pub async fn call(
        &self,
        method: &str,
        url: &str,
        who: Option<(&str, bool)>,
        body: &str,
    ) -> (u16, axum::http::HeaderMap, String) {
        let mut b = axum::http::Request::builder().method(method).uri(url);
        if let Some((u, csrf)) = who {
            b = b.header("x-test-user", u);
            if csrf {
                b = b.header("x-test-csrf", "1");
            }
        }
        let req = b.body(Body::from(body.to_string())).unwrap();
        let res = self.app.clone().oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        let bytes = body.collect().await.unwrap().to_bytes();
        let text = String::from_utf8_lossy(&bytes).to_string();
        (parts.status.as_u16(), parts.headers, text)
    }
}
