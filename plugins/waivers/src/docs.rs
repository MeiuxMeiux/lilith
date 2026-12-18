//! Documents and their insert-only versions: create, publish, read the current one.

use lilith_store::{params, AuditEvent, Conn, Ulid};
use serde_json::json;

use crate::chain;
use crate::model::{slug, text, Error, Expiry, Result, Version, MAX_BODY, MAX_TITLE};
use crate::Waivers;

const VSQL: &str = "SELECT d.id, d.slug, d.title, v.n FROM waivers_versions v
    JOIN waivers_docs d ON d.id = v.doc";

/// Read version `n` (or the newest published at or before `at` when `n` is `None`).
pub(crate) fn version(c: &Conn<'_>, slug: &str, n: Option<i64>, at: i64) -> Result<Version> {
    let head: Option<(String, String, String, i64)> = match n {
        Some(n) => c.opt(
            &format!("{VSQL} WHERE d.slug = ?1 AND v.n = ?2"),
            params![slug, n],
        )?,
        None => c.opt(
            &format!("{VSQL} WHERE d.slug = ?1 AND v.published_ms <= ?2 ORDER BY v.n DESC LIMIT 1"),
            params![slug, at],
        )?,
    };
    let (doc, slug, title, n) = head.ok_or(Error::Unknown)?;
    let (body_md, sha256, published_ms, days): (String, String, i64, Option<i64>) = c.one(
        "SELECT body_md, sha256, published_ms, valid_days FROM waivers_versions WHERE doc = ?1 AND n = ?2",
        params![doc, n],
    )?;
    let (end,): (Option<i64>,) = c.one(
        "SELECT season_end_ms FROM waivers_versions WHERE doc = ?1 AND n = ?2",
        params![doc, n],
    )?;
    let expiry = days.map_or(Expiry::SeasonEnd(end.unwrap_or(0)), Expiry::Days);
    Ok(Version {
        doc,
        slug,
        title,
        n,
        body_md,
        sha256,
        published_ms,
        expiry,
    })
}

impl Waivers {
    /// A new document (no versions yet). `require_latest`: only a signature on the
    /// newest version counts in [`Waivers::valid_for`]; otherwise any unexpired one.
    pub fn create_doc(
        &self,
        by: &str,
        s: &str,
        title: &str,
        require_latest: bool,
    ) -> Result<String> {
        let (s, title) = (slug(s)?.to_string(), text(title, MAX_TITLE, "bad_title")?);
        let (id, now) = (Ulid::new().to_string(), self.now());
        self.db.write_audited(|c| {
            let taken: Option<(String,)> = c.opt("SELECT id FROM waivers_docs WHERE slug = ?1", [&s])?;
            if taken.is_some() {
                return Ok((Err(Error::Exists), None));
            }
            c.execute(
                "INSERT INTO waivers_docs (id, slug, title, require_latest, created_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, s, title, require_latest, now],
            )?;
            let data = json!({ "title": title, "require_latest": require_latest }).to_string();
            Ok((Ok(id.clone()), Some(ev(by, "waivers.doc", &s, data))))
        })?
    }

    /// Change the `require_latest` setting (signed rows are untouched), audited.
    pub fn set_require_latest(&self, by: &str, s: &str, on: bool) -> Result<()> {
        self.db.write_audited(|c| {
            let n = c.execute(
                "UPDATE waivers_docs SET require_latest = ?1 WHERE slug = ?2",
                params![on, s],
            )?;
            if n == 0 {
                return Ok((Err(Error::Unknown), None));
            }
            let data = json!({ "require_latest": on }).to_string();
            Ok((Ok(()), Some(ev(by, "waivers.setting", s, data))))
        })?
    }

    /// Publish the next version of `s` (insert-only; nothing already signed changes).
    pub fn publish(&self, by: &str, s: &str, body: &str, expiry: Expiry) -> Result<i64> {
        let body = text(body, MAX_BODY, "bad_body")?;
        let (days, end) = crate::admin::expiry_cols(expiry, self.now())?;
        let (sha, now) = (chain::sha(body.as_bytes()), self.now());
        self.db.write_audited(|c| {
            let doc: Option<(String,)> = c.opt("SELECT id FROM waivers_docs WHERE slug = ?1", [s])?;
            let Some((doc,)) = doc else { return Ok((Err(Error::Unknown), None)) };
            let n = crate::admin::next_n(c, &doc)?;
            c.execute(
                "INSERT INTO waivers_versions (doc, n, body_md, sha256, published_ms, valid_days, season_end_ms, by_user)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![doc, n, body, sha, now, days, end, by],
            )?;
            chain::append(c, "publish", &format!("{doc}#{n}"), now)?;
            let data = json!({ "slug": s, "n": n, "sha256": sha }).to_string();
            Ok((Ok(n), Some(ev(by, "waivers.publish", s, data))))
        })?
    }

    /// The newest published version of `s` now.
    pub fn current(&self, s: &str) -> Result<Version> {
        let now = self.now();
        self.db.read(|c| Ok(version(c, s, None, now)))?
    }
}

pub(crate) fn ev(actor: &str, action: &str, target: &str, data: String) -> AuditEvent {
    AuditEvent {
        actor: actor.into(),
        action: action.into(),
        target: target.into(),
        data,
    }
}
