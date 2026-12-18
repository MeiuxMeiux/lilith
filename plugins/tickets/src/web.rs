//! Public routes (W7-05b), mounted by the kernel gate at `/p/tickets` (disabled = 404):
//! - `GET  /new` (`text/html`: the no-JS [`page`]) -> `{fields, csrf?}`: bot-check hidden
//!   fields (honeypot `website` empty) plus the CSRF token when signed in.
//! - `POST /new` multipart `{title, body, kind, page_url?, shot? (<= 3 files)}` -> 201
//!   `{number}`. A member with a valid `x-csrf-token` (or no-JS `csrf` field) skips the
//!   bot check (bad token: 403 `csrf`); anyone else passes it, or the host [`Hold`]s it
//!   (200 `{held}`, nothing filed), or 403 `bot`. Also 429, 503 `busy`, 422, 507.

use std::fmt;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{Extensions, HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Panel, Plugin};

use crate::check::{ATTACH_MAX_BYTES, ATTACH_MAX_COUNT};
use crate::{Book, Tickets};

#[path = "web_audit.rs"]
pub mod audit;
#[path = "web_gate.rs"]
pub mod gate;
#[path = "web_intake.rs"]
pub mod intake;
#[path = "web_new.rs"]
mod new;
#[path = "web_objects.rs"]
pub mod objects;
#[path = "web_page.rs"]
pub mod page;
#[path = "web_reply.rs"]
mod reply;
#[path = "web_words.rs"]
pub mod words;

pub use gate::Gate;
pub use intake::Intake;
pub use objects::Objects;
pub use page::{Note, View};
pub use reply::{fail, json, refuse, Hold};

/// Body cap for `POST /new`: three full-size shots plus text and form overhead.
pub const BODY_LIMIT: usize = ATTACH_MAX_COUNT * ATTACH_MAX_BYTES + 64 * 1024;
/// Multipart part cap: four text fields, three shots, the five bot fields and the five
/// anchor fields of a pinned report (DS-49).
pub const MAX_PARTS: usize = 17;

/// The signed-in caller (from the session cookie) and whether its CSRF header matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub id: String,
    pub csrf_ok: bool,
}

/// What the routes ask of the host server.
pub trait Host: Send + Sync {
    /// The caller from the session cookie, if signed in.
    fn who(&self, head: &HeaderMap) -> Option<Caller>;
    /// The per-client token bucket: `Err(secs)` = retry after that many seconds.
    fn throttle(&self, req: &Request) -> Result<(), u64>;
    /// True when the bot check passes for these text fields.
    fn bot(&self, head: &Parts, fields: &[(String, String)]) -> bool;
    /// A post that failed [`Host::bot`]: kept for review, limited, or refused (default).
    fn hold(&self, _head: &Parts, _fields: &[(String, String)]) -> Hold {
        Hold::Refused
    }
    /// Fresh hidden fields for the form (the honeypot included, empty).
    fn form(&self) -> Vec<(String, String)>;
    /// The CSRF token a signed-in caller sends back as `x-csrf-token`.
    fn csrf(&self, _head: &HeaderMap) -> Option<String> {
        None
    }
    /// The no-JS page for `view` at `code` (W7-05g; `ext`: request extensions). `None` = JSON.
    fn page(
        &self,
        _head: &HeaderMap,
        _ext: &Extensions,
        _code: StatusCode,
        _view: &View,
    ) -> Option<Response> {
        None
    }
    /// Multipart parts in order (repeats kept, no copies); `None`: malformed or > [`MAX_PARTS`].
    fn parts(&self, content_type: &str, body: &Bytes) -> Option<Vec<(String, Bytes)>>;
}

/// The wired plugin: the book, the host, the media object store and the byte quota
/// all ticket screenshots share, and the decode [`Gate`] (process-wide by default).
#[derive(Clone)]
pub struct TicketsWeb {
    book: Book,
    host: Arc<dyn Host>,
    objects: Objects,
    quota: u64,
    gate: Gate,
    intake: Intake,
}

impl fmt::Debug for TicketsWeb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TicketsWeb")
            .field("book", &self.book)
            .finish_non_exhaustive()
    }
}

impl TicketsWeb {
    pub fn new(book: Book, host: Arc<dyn Host>, objects: Objects, quota: u64) -> Self {
        Self {
            book,
            host,
            objects,
            quota,
            gate: Gate::shared(),
            intake: Intake::shared(),
        }
    }

    pub fn book(&self) -> &Book {
        &self.book
    }
}

impl Plugin for TicketsWeb {
    fn manifest(&self) -> &'static str {
        Tickets::default().manifest()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        Tickets::default().migrations()
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new()
            .route("/ping", get(|| async { "tickets ok" }))
            .route("/new", get(page::form).post(new::create))
            .with_state(self.clone());
        Some(r)
    }
    fn panels(&self) -> Vec<Panel> {
        Tickets::default().panels()
    }
}
