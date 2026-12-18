//! Cursor rows: which (community, kind) is due, and how a landed page or a failure
//! moves it. Every function runs inside the caller's transaction, so a page's items
//! and its cursor commit together (a kill resumes at the last landed page).

use lilith_store::{params, Conn, Result};

use crate::item::{Kind, RawItem};
use crate::source::PageReq;

/// A due cursor, with its watch's source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Due {
    pub community: String,
    pub kind: Kind,
    pub source: String,
    pub before: Option<i64>,
    pub floor: i64,
    pub top: Option<i64>,
    pub head: Option<i64>,
    pub failures: i64,
}

const DUE: &str = "SELECT json_array(c.community, c.kind, w.source, c.before, c.floor, c.top,
      c.head, c.done_at, c.failures)
    FROM dantalion_cursors c JOIN dantalion_watches w ON w.community = c.community
    WHERE w.paused = 0 AND c.retry_at <= ?1 AND (c.done_at IS NULL OR c.done_at + ?2 <= ?1)
    ORDER BY c.done_at IS NOT NULL, c.retry_at, c.community, c.kind LIMIT 1";

type Row = (
    String,
    String,
    String,
    Option<i64>,
    i64,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    i64,
);

/// The next cursor to fetch at `now` (ms); a finished pass older than `refresh` ms
/// comes back as a new pass whose floor is the old head.
pub(crate) fn next(c: &Conn<'_>, now: i64, refresh: i64) -> Result<Option<Due>> {
    let Some((j,)) = c.opt::<(String,)>(DUE, params![now, refresh])? else {
        return Ok(None);
    };
    let r: Option<Row> = serde_json::from_str(&j).ok();
    let Some((community, kind, source, before, floor, top, head, done_at, failures)) = r else {
        return Ok(None);
    };
    let Some(kind) = Kind::parse(&kind) else {
        return Ok(None);
    };
    let fresh = done_at.is_some();
    Ok(Some(Due {
        community,
        kind,
        source,
        before: if fresh { None } else { before },
        floor: if fresh { head.unwrap_or(floor) } else { floor },
        top: if fresh { None } else { top },
        head,
        failures,
    }))
}

impl Due {
    pub fn req(&self, limit: usize) -> PageReq<'_> {
        PageReq {
            community: &self.community,
            kind: self.kind,
            before: self.before,
            after: self.floor,
            limit,
        }
    }
}

const LAND: &str = "UPDATE dantalion_cursors SET before = ?3, floor = ?4, top = ?5, head = ?6,
    done_at = ?7, retry_at = 0, failures = 0, last_error = '', pages = pages + 1,
    items = items + ?8 WHERE community = ?1 AND kind = ?2";

/// Move the cursor past a landed page (`items` newest first). True when the pass ended.
pub(crate) fn land(
    c: &Conn<'_>,
    d: &Due,
    items: &[RawItem],
    limit: usize,
    now: i64,
) -> Result<bool> {
    let top = d.top.max(items.first().map(|i| i.created));
    let done = items.len() < limit;
    let (before, top, head, done_at) = match (done, items.last()) {
        (false, Some(last)) => {
            // Exclusive bound one past the oldest re-asks for its ties (upserts absorb
            // them); if that would not move, step past them so a pass always ends.
            let b = last.created + 1;
            let b = if Some(b) == d.before { last.created } else { b };
            (Some(b), top, d.head, None)
        }
        _ => (None, None, d.head.max(top), Some(now)),
    };
    let n = i64::try_from(items.len()).unwrap_or(i64::MAX);
    let p = params![
        d.community,
        d.kind.as_str(),
        before,
        d.floor,
        top,
        head,
        done_at,
        n
    ];
    c.execute(LAND, p)?;
    Ok(done)
}

const FAIL: &str = "UPDATE dantalion_cursors SET failures = failures + 1, retry_at = ?3,
    last_error = ?4 WHERE community = ?1 AND kind = ?2";

/// Record a failure; the cursor waits `backoff * 2^failures` ms (capped at 64x).
pub(crate) fn fail(c: &Conn<'_>, d: &Due, msg: &str, now: i64, backoff: i64) -> Result<()> {
    let wait = backoff.saturating_mul(1 << d.failures.clamp(0, 6));
    let msg: String = msg.chars().take(200).collect();
    let p = params![d.community, d.kind.as_str(), now.saturating_add(wait), msg];
    c.execute(FAIL, p).map(drop)
}

/// When `source` was last asked (ms).
pub(crate) fn last_asked(c: &Conn<'_>, source: &str) -> Result<Option<i64>> {
    let q = "SELECT last_at FROM dantalion_throttle WHERE source = ?1";
    Ok(c.opt::<(i64,)>(q, [source])?.map(|(t,)| t))
}

/// Stamp `source` as asked at `at` (ms), before the request leaves.
pub(crate) fn stamp(c: &Conn<'_>, source: &str, at: i64) -> Result<()> {
    let q = "INSERT INTO dantalion_throttle (source, last_at) VALUES (?1, ?2)
        ON CONFLICT (source) DO UPDATE SET last_at = excluded.last_at";
    c.execute(q, params![source, at]).map(drop)
}
