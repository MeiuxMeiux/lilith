//! The intake budget (SEC-T2): every `POST /new` body holds its size in permits of one
//! process-wide byte semaphore (4 bodies at the ceiling) from before it is read until
//! the answer, so a burst of slow or huge anonymous posts cannot stack up memory. No
//! room right now = 503 `busy` with `Retry-After`; nothing waits on it. Text parts are
//! capped by name before UTF-8 or the bot judge ([`text_cap`]).

use std::sync::{Arc, LazyLock};

use axum::http::{header, HeaderMap};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::BODY_LIMIT;
use crate::check::{BODY_MAX, TITLE_MAX, URL_MAX};

/// Bodies at the ceiling the shared budget holds at once.
pub const INTAKE_BODIES: usize = 4;

static SHARED: LazyLock<Intake> = LazyLock::new(|| Intake::new(INTAKE_BODIES * BODY_LIMIT));

/// A byte budget for bodies in flight; clones share it.
#[derive(Debug, Clone)]
pub struct Intake {
    sem: Arc<Semaphore>,
}

impl Intake {
    /// A private budget of `bytes` (tests, or a host sizing its own); at least one
    /// full body.
    pub fn new(bytes: usize) -> Self {
        let n = bytes.clamp(BODY_LIMIT, u32::MAX as usize);
        Self {
            sem: Arc::new(Semaphore::new(n)),
        }
    }

    /// The process-wide budget every [`super::TicketsWeb`] uses by default.
    pub fn shared() -> Self {
        SHARED.clone()
    }

    /// Room for `bytes` (at most [`BODY_LIMIT`]) right now, or `None`.
    pub fn take(&self, bytes: usize) -> Option<OwnedSemaphorePermit> {
        let n = u32::try_from(bytes.min(BODY_LIMIT)).ok()?;
        self.sem.clone().try_acquire_many_owned(n).ok()
    }

    /// Bytes free right now.
    pub fn free(&self) -> usize {
        self.sem.available_permits()
    }
}

/// What a body may hold: its declared length, else the ceiling. `None` = declared over
/// the ceiling (413 before a byte is read).
pub fn claim(h: &HeaderMap) -> Option<usize> {
    let len = h.get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok());
    match len.map(str::parse::<usize>) {
        None => Some(BODY_LIMIT),
        Some(Ok(n)) if n <= BODY_LIMIT => Some(n),
        Some(_) => None,
    }
}

/// Byte cap for a text part and the field a refusal names (4 bytes per allowed
/// character; bot and other hidden fields 4 KiB as `form`). Checked before UTF-8
/// validation and the bot judge.
pub fn text_cap(name: &str) -> (usize, &'static str) {
    match name {
        "title" => (TITLE_MAX * 4, "title"),
        "body" => (BODY_MAX * 4, "body"),
        "kind" => (16, "kind"),
        "page_url" => (URL_MAX, "page_url"),
        _ => (4096, "form"),
    }
}

impl super::TicketsWeb {
    /// The same web over another intake budget (tests; a host sizing its own).
    #[must_use]
    pub fn with_intake(mut self, intake: Intake) -> Self {
        self.intake = intake;
        self
    }
}

/// The client's User-Agent as context: printable characters only, cut to the cap (it
/// is host-observed metadata, not the reporter's text, so cutting is not truncation).
pub fn user_agent(h: &axum::http::HeaderMap) -> String {
    let ua = h
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok());
    let ua = ua.unwrap_or("").chars().filter(|c| !c.is_control());
    ua.take(crate::check::USER_AGENT_MAX).collect()
}
