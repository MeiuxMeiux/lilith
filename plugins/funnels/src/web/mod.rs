//! `/p/funnels` web: public step pages and the capture POST ([`public`]), and the
//! admin read API ([`admin`]). Visitors keep their variant through a first-party cookie;
//! a visitor sending GPC or DNT gets no cookie and counts only in anonymous totals.

pub mod admin;
mod capture;
pub mod edit;
pub mod export;
mod index;
pub mod page;
mod public;

use std::sync::Arc;

use axum::http::{header, HeaderMap};
use axum::Router;

use crate::book::Book;
use crate::error::Result;
use crate::ports::{BotCheck, MailList, Session};

/// The first-party visitor cookie (random, never derived from the visitor).
pub const COOKIE: &str = "__Host-lilith-fv";
/// The id anonymous (GPC/DNT) visitors are assigned under: one shared variant.
const ANON: &str = "anonymous-visitor";

/// What the web half needs from the host.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds host ports, never printed
pub struct Web {
    pub book: Book,
    pub bot: Arc<dyn BotCheck>,
    pub mail: Arc<dyn MailList>,
    pub session: Arc<dyn Session>,
}

/// Public pages, the capture POST and the admin API.
pub fn router(w: Web) -> Router {
    public::router(w.clone())
        .merge(admin::router(w.clone()))
        .merge(edit::router(w.clone()))
        .merge(export::router(w.clone()))
        .merge(index::router(w))
}

/// GPC or DNT is set: no cookie, no per-variant count.
pub fn opted_out(head: &HeaderMap) -> bool {
    ["sec-gpc", "dnt"]
        .iter()
        .any(|h| head.get(*h).and_then(|v| v.to_str().ok()).map(str::trim) == Some("1"))
}

/// The visitor cookie's value, when it is well formed.
pub fn visitor(head: &HeaderMap) -> Option<String> {
    head.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().strip_prefix(COOKIE)?.strip_prefix('='))
        .find(|v| v.len() == 32 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_owned)
}

/// Who the visitor is for assignment: (id, new cookie to set, counted by variant).
fn who(head: &HeaderMap) -> Result<(String, Option<String>, bool)> {
    if opted_out(head) {
        return Ok((ANON.into(), None, false));
    }
    if let Some(v) = visitor(head) {
        return Ok((v, None, true));
    }
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| crate::Error::Seal(format!("random: {e}")))?;
    let v: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let c = format!("{COOKIE}={v}; Path=/; Max-Age=31536000; Secure; HttpOnly; SameSite=Lax");
    Ok((v, Some(c), true))
}

impl Book {
    /// (id, title) of the funnel at `slug`.
    pub fn funnel(&self, slug: &str) -> Result<Option<(String, String)>> {
        let q = "SELECT id, title FROM funnels_funnels WHERE slug = ?1";
        Ok(self.store.read(|c| c.opt::<(String, String)>(q, [slug]))?)
    }
}
