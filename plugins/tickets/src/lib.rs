//! Tickets (card W7-05a): bug reports, questions and ideas, with screenshots.
//!
//! - [`model`] holds the closed sets ([`Kind`], [`Status`]) and the transitions table;
//!   resolved and wontfix reopen to triaged only.
//! - [`check`] enforces caps (typed errors, never truncation) and the own-origin
//!   `page_url` guard. Bodies are plain text; nothing renders user HTML.
//! - [`Book`] keeps tickets, comments, attachments and the append-only
//!   `tickets_events` log. There is no delete API: spam is wontfix + hidden.
//! - Attachments go through lilith-media ingest (typed by magic, PNG/JPEG/WebP only,
//!   4 MB cap, re-encoded so EXIF/GPS never survive), at most 3 per ticket.
//!
//! Registration is compile-time only. Tables start with `tickets_`, migrations are
//! additive, routes mount under `/p/tickets` ([`web`], W7-05b). Disabled = inert.

pub mod anchor;
pub mod book;
pub mod check;
pub mod error;
pub mod export;
pub mod model;
pub mod row;
pub mod web;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Panel, Plugin};

pub use anchor::Anchor;
pub use book::{Book, Clock, Filter, NewTicket, ReporterView, Summary};
pub use error::{Error, Result};
pub use model::{Kind, Reporter, Status};
pub use row::{Attachment, Comment, Event, Ticket};
pub use web::{Caller, Host, TicketsWeb};

/// The plugin. `Default` has no book wired (manifest and contract checks only).
#[derive(Debug, Default, Clone)]
pub struct Tickets {
    book: Option<Book>,
}

impl Tickets {
    /// The plugin over the host's book.
    pub fn new(book: Book) -> Self {
        Self { book: Some(book) }
    }

    /// The wired book, if any.
    pub fn book(&self) -> Option<&Book> {
        self.book.as_ref()
    }
}

impl Plugin for Tickets {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![
            MigrationSrc {
                version: 1,
                sql: include_str!("../migrations/0001_init.sql"),
            },
            MigrationSrc {
                version: 2,
                sql: include_str!("../migrations/0002_charged.sql"),
            },
            MigrationSrc {
                version: 3,
                sql: include_str!("../migrations/0003_anchor.sql"),
            },
        ]
    }
    fn routes(&self) -> Option<Router> {
        Some(Router::new().route("/ping", get(|| async { "tickets ok" })))
    }
    fn panels(&self) -> Vec<Panel> {
        vec![Panel {
            id: "tickets".into(),
            title: "Tickets".into(),
        }]
    }
}
