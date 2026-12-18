//! Tickets plugin wiring (W7-05b): the public report form over a store handle walled to
//! `tickets_` (SECURITY-REVIEW-1 P9, [`book`]) and the
//! [`Host`] it asks: session + `x-csrf-token` (members skip the bot check), a token bucket,
//! Anansi judging (or holding, no-JS) anonymous reports ([`bot`]), strict multipart, audit
//! rows (SEC-T11). Shots in `<data>/media`. At `/p/tickets/*`; staff API: [`admin`].

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{header, Extensions, HeaderMap, StatusCode};
use axum::response::Response;
use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Sessions, CSRF_HEADER};
use lilith_kernel::config::Loaded;
use lilith_kernel::limits::{Limit, RateLimit};
use lilith_plugin_tickets::web::{Hold, Objects, View, MAX_PARTS};
use lilith_plugin_tickets::{Book, Caller, Host, Tickets, TicketsWeb};
use lilith_sdk::Plugin;
use lilith_storage::LocalStore;
use lilith_store::Store;

#[path = "tickets_admin.rs"]
pub mod admin;
#[path = "tickets_bot.rs"]
pub mod bot;
#[path = "tickets_page.rs"]
pub mod page;
#[path = "tickets_book.rs"]
pub mod walled;

pub use walled::book;

/// Plugin id (table prefix, permission namespace, gate key).
pub const ID: &str = "tickets";
/// Every ticket screenshot together: 256 MiB.
pub const QUOTA: u64 = 256 * 1024 * 1024;
/// Public requests per client: a burst of 5, then one every 10 seconds.
pub const PUBLIC_LIMIT: Limit = Limit {
    burst: 5,
    per_sec: 0.1,
};

/// Host services for the public route over lilithd's sessions and store.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct TicketsHost {
    sessions: Sessions,
    store: Store,
    limit: RateLimit,
    guard: bot::Guard,
}

impl TicketsHost {
    pub fn new(sessions: Sessions, store: Store) -> Result<Self, String> {
        let guard = bot::build(&store)?;
        let limit = crate::wire::anansi::limiter(PUBLIC_LIMIT);
        Ok(Self {
            sessions,
            store,
            limit,
            guard,
        })
    }

    /// The live session token from the cookie, if it resolves.
    fn token<'a>(&self, head: &'a HeaderMap) -> Option<(&'a str, String)> {
        let cookie = head.get(header::COOKIE)?.to_str().ok()?;
        let token = from_cookie_header(cookie)?;
        let s = self.sessions.resolve(&self.store, token).ok()?;
        Some((token, s.user.to_string()))
    }
}

impl Host for TicketsHost {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let (token, id) = self.token(head)?;
        let csrf = head.get(CSRF_HEADER).and_then(|v| v.to_str().ok());
        let csrf_ok = csrf.is_some_and(|c| ct_eq(c, &csrf_for(token)));
        Some(Caller { id, csrf_ok })
    }
    fn csrf(&self, head: &HeaderMap) -> Option<String> {
        self.token(head).map(|(t, _)| csrf_for(t))
    }
    fn throttle(&self, req: &Request) -> Result<(), u64> {
        self.limit.check(req)
    }
    fn bot(&self, head: &Parts, fields: &[(String, String)]) -> bool {
        bot::judge(&self.guard, head, fields)
    }
    fn hold(&self, head: &Parts, fields: &[(String, String)]) -> Hold {
        bot::hold(&self.guard, head, fields)
    }
    fn form(&self) -> Vec<(String, String)> {
        bot::form(&self.guard)
    }
    fn page(&self, h: &HeaderMap, x: &Extensions, c: StatusCode, v: &View) -> Option<Response> {
        Some(page::page(h, x, c, v))
    }
    fn parts(&self, content_type: &str, body: &Bytes) -> Option<Vec<(String, Bytes)>> {
        let b = crate::multipart::boundary(content_type)?;
        let spans = crate::multipart::spans(body, &b, MAX_PARTS)?;
        Some(
            spans
                .into_iter()
                .map(|s| (s.name, body.slice(s.data)))
                .collect(),
        )
    }
}

/// Own origin for `page_url`: `https://<domain>` when configured, else the listen address.
pub fn origin(loaded: &Loaded, listen: &str) -> String {
    match &loaded.config.domain {
        Some(d) => format!("https://{}", d.to_ascii_lowercase()),
        None => format!("http://{}", listen.to_ascii_lowercase()),
    }
}

/// The book over `origin` and the media object store (the media dir is made if missing;
/// nothing is ever removed).
pub fn parts(store: &Store, loaded: &Loaded, origin: &str) -> Result<(Book, Objects), String> {
    let book = book(store, origin)?;
    let dir = loaded.data.media();
    std::fs::create_dir_all(&dir).map_err(|e| format!("media dir: {e}"))?;
    let objects = LocalStore::new(&dir).map_err(|e| e.to_string())?;
    Ok((book, Arc::new(objects)))
}

/// The tickets plugin over `store`, the public routes wired (bare plugin on a wiring
/// failure, so migrations still run and the gate still answers).
pub fn plugin(
    store: &Store,
    sessions: &Sessions,
    loaded: &Loaded,
    listen: &str,
) -> Arc<dyn Plugin> {
    let host = TicketsHost::new(sessions.clone(), store.clone());
    match host.and_then(|h| Ok((h, parts(store, loaded, &origin(loaded, listen))?))) {
        Ok((h, (book, objects))) => Arc::new(TicketsWeb::new(book, Arc::new(h), objects, QUOTA)),
        Err(e) => {
            tracing::error!(error = %e, "tickets wiring failed; routes off");
            Arc::new(Tickets::default())
        }
    }
}
