//! Admin drafts: write a version without publishing it, then publish it by number (the
//! panel's flow). Drafts and versions share one numbering per document; a draft older
//! than the live version cannot be published (it would hide behind it).

use lilith_store::{params, Conn};
use serde_json::json;

use crate::chain;
use crate::docs::ev;
use crate::model::{text, Error, Expiry, Result, MAX_BODY, MAX_DAYS};
use crate::Waivers;

/// The next free number for `doc` across versions and drafts.
pub(crate) fn next_n(c: &Conn<'_>, doc: &str) -> lilith_store::Result<i64> {
    let (n,): (i64,) = c.one(
        "SELECT MAX(COALESCE((SELECT MAX(n) FROM waivers_versions WHERE doc = ?1), 0),
                    COALESCE((SELECT MAX(n) FROM waivers_drafts WHERE doc = ?1), 0)) + 1",
        [doc],
    )?;
    Ok(n)
}

/// `(days, season_end_ms)` columns for an expiry, checked at `now`.
pub(crate) fn expiry_cols(e: Expiry, now: i64) -> Result<(Option<i64>, Option<i64>)> {
    match e {
        Expiry::Days(d) if (1..=MAX_DAYS).contains(&d) => Ok((Some(d), None)),
        Expiry::SeasonEnd(t) if t > now => Ok((None, Some(t))),
        _ => Err(Error::Invalid("bad_expiry")),
    }
}

fn slug_of(c: &Conn<'_>, doc: &str) -> lilith_store::Result<Option<String>> {
    Ok(
        c.opt::<(String,)>("SELECT slug FROM waivers_docs WHERE id = ?1", [doc])?
            .map(|r| r.0),
    )
}

impl Waivers {
    /// Save a draft of document `doc` (by id); returns its number. Not audited (nothing
    /// is public until publish), but chained.
    pub fn draft(&self, by: &str, doc: &str, body: &str, expiry: Expiry) -> Result<i64> {
        let body = text(body, MAX_BODY, "bad_body")?;
        let now = self.now();
        let (days, end) = expiry_cols(expiry, now)?;
        let sha = chain::sha(body.as_bytes());
        self.db.write(|c| {
            if slug_of(c, doc)?.is_none() {
                return Ok(Err(Error::Unknown));
            }
            let n = next_n(c, doc)?;
            c.execute(
                "INSERT INTO waivers_drafts (doc, n, body_md, sha256, valid_days, season_end_ms, by_user, created_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![doc, n, body, sha, days, end, by, now],
            )?;
            chain::append(c, "draft", &format!("{doc}#{n}"), now)?;
            Ok(Ok(n))
        })?
    }

    /// Publish draft `n` of document `doc` (by id): it becomes version `n`, audited.
    pub fn publish_draft(&self, by: &str, doc: &str, n: i64) -> Result<()> {
        let now = self.now();
        self.db.write_audited(|c| {
            let Some(slug) = slug_of(c, doc)? else { return Ok((Err(Error::Unknown), None)) };
            let row: Option<(String, String, Option<i64>, Option<i64>)> = c.opt(
                "SELECT body_md, sha256, valid_days, season_end_ms FROM waivers_drafts WHERE doc = ?1 AND n = ?2",
                params![doc, n],
            )?;
            let Some((body, sha, days, end)) = row else { return Ok((Err(Error::Unknown), None)) };
            let (top,): (i64,) =
                c.one("SELECT COALESCE(MAX(n), 0) FROM waivers_versions WHERE doc = ?1", [doc])?;
            if n == top || c.opt::<(i64,)>("SELECT n FROM waivers_versions WHERE doc = ?1 AND n = ?2", params![doc, n])?.is_some() {
                return Ok((Err(Error::Exists), None));
            }
            if n < top {
                return Ok((Err(Error::NotLatest), None));
            }
            if end.is_some_and(|e| e <= now) {
                return Ok((Err(Error::Invalid("bad_expiry")), None));
            }
            c.execute(
                "INSERT INTO waivers_versions (doc, n, body_md, sha256, published_ms, valid_days, season_end_ms, by_user)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![doc, n, body, sha, now, days, end, by],
            )?;
            chain::append(c, "publish", &format!("{doc}#{n}"), now)?;
            let data = json!({ "slug": slug, "n": n, "sha256": sha }).to_string();
            Ok((Ok(()), Some(ev(by, "waivers.publish", &slug, data))))
        })?
    }
}
