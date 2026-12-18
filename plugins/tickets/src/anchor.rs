//! Anchors (feedback kit): the spot on a page a ticket is pinned to.
//!
//! A pin is re-placed by its CSS `selector` first, then by `x_pct` / `y_pct` of the page.
//! `viewport` (`WxH`) and `skin` say what the reporter was looking at. Every field is
//! checked (typed errors, never cut); the selector is a plain CSS path, no markup.
//! Rows are append-only: re-pinning adds a row and the newest one wins.

use serde::Serialize;

use crate::book::{event, Book};
use crate::{Error, Result};

pub const SELECTOR_MAX: usize = 300;
pub const SKIN_MAX: usize = 40;
const VIEWPORT_MAX: u32 = 20_000;

/// One pinned spot.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Anchor {
    pub x_pct: f64,
    pub y_pct: f64,
    pub selector: String,
    pub viewport: String,
    pub skin: String,
}

impl lilith_store::FromRow for Anchor {
    fn from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            x_pct: r.get(0)?,
            y_pct: r.get(1)?,
            selector: r.get(2)?,
            viewport: r.get(3)?,
            skin: r.get(4)?,
        })
    }
}

fn pct(v: f64) -> bool {
    v.is_finite() && (0.0..=100.0).contains(&v)
}

fn selector_ok(s: &str) -> bool {
    s.chars()
        .all(|c| c.is_ascii_alphanumeric() || " #.-_>:()[]=\"'*+~,".contains(c))
}

fn viewport_ok(s: &str) -> bool {
    let dim = |d: &str| {
        !d.is_empty()
            && d.len() <= 5
            && d.bytes().all(|b| b.is_ascii_digit())
            && d.parse::<u32>()
                .is_ok_and(|n| (1..=VIEWPORT_MAX).contains(&n))
    };
    s.is_empty() || s.split_once('x').is_some_and(|(w, h)| dim(w) && dim(h))
}

impl Anchor {
    /// Every guard: percents in 0..=100, a plain selector, `WxH`, a slug skin.
    pub fn check(&self) -> Result<()> {
        if !pct(self.x_pct) || !pct(self.y_pct) {
            return Err(Error::BadAnchor("position must be 0 to 100 percent"));
        }
        crate::check::line("selector", &self.selector, SELECTOR_MAX, false)?;
        if !selector_ok(&self.selector) {
            return Err(Error::BadAnchor(
                "selector has characters outside a plain CSS path",
            ));
        }
        if !viewport_ok(&self.viewport) {
            return Err(Error::BadAnchor("viewport must be WIDTHxHEIGHT"));
        }
        crate::check::line("skin", &self.skin, SKIN_MAX, false)?;
        if !self
            .skin
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(Error::BadAnchor("skin must be a lowercase slug"));
        }
        Ok(())
    }

    /// From submitted form fields: `None` when no `x_pct` was sent (an unpinned report).
    pub fn from_fields<'a>(get: impl Fn(&str) -> Option<&'a str>) -> Result<Option<Self>> {
        let Some(x) = get("x_pct") else {
            return Ok(None);
        };
        let num = |v: Option<&str>| v.and_then(|s| s.trim().parse::<f64>().ok());
        let (Some(x_pct), Some(y_pct)) = (num(Some(x)), num(get("y_pct"))) else {
            return Err(Error::BadAnchor("position must be 0 to 100 percent"));
        };
        let s = |k| get(k).unwrap_or("").to_string();
        let a = Self {
            x_pct,
            y_pct,
            selector: s("selector"),
            viewport: s("viewport"),
            skin: s("skin"),
        };
        a.check()?;
        Ok(Some(a))
    }
}

impl Book {
    /// Pin ticket `id` to a spot; logs an `anchored` event in the same transaction.
    pub fn pin(&self, id: &str, a: &Anchor, actor: &str) -> Result<()> {
        a.check()?;
        let now = self.now();
        self.write(|c| {
            let (n,): (i64,) = c.one("SELECT COUNT(*) FROM tickets_tickets WHERE id = ?1", [id])?;
            if n == 0 {
                return Err(Error::NoTicket(id.to_string()));
            }
            c.execute(
                "INSERT INTO tickets_anchors (ticket_id, x_pct, y_pct, selector, viewport, skin, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![id, a.x_pct, a.y_pct, a.selector, a.viewport, a.skin, now],
            )?;
            let detail = format!("{:.2},{:.2}", a.x_pct, a.y_pct);
            event(c, id, "anchored", &detail, actor, now)
        })
    }

    /// The newest pin of ticket `id`, if it has one.
    pub fn anchor(&self, id: &str) -> Result<Option<Anchor>> {
        self.read(|c| {
            Ok(c.opt(
                "SELECT x_pct, y_pct, selector, viewport, skin FROM tickets_anchors
                 WHERE ticket_id = ?1 ORDER BY id DESC LIMIT 1",
                [id],
            )?)
        })
    }
}
