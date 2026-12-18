//! Admin reads in the panel's shapes: documents with versions and drafts (newest
//! first), and the signed list of one document filtered by dependent and expiry.

use lilith_store::{params, Conn};
use serde_json::{json, Value};

use crate::day::{ending_at, iso};
use crate::model::{Result, DAY_MS};
use crate::Waivers;

/// "Expiring soon" means within this many days.
pub const SOON_DAYS: i64 = 30;

/// Which signed rows to list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expiring {
    All,
    Soon,
    Expired,
}

/// `(n, sha256, body_md, meta)`; meta packs the rest (rows read at most 4 columns).
type Row = (i64, String, String, String);

fn int(m: &Value, k: &str) -> Option<i64> {
    m.get(k).and_then(Value::as_i64)
}

fn versions(c: &Conn<'_>, doc: &str) -> lilith_store::Result<Vec<Value>> {
    let rows: Vec<Row> = c.all(
        "SELECT n, sha256, body_md, json_object('p', published_ms, 'd', valid_days, 'e', season_end_ms)
           FROM waivers_versions WHERE doc = ?1
         UNION ALL
         SELECT d.n, d.sha256, d.body_md, json_object('p', NULL, 'd', d.valid_days, 'e', d.season_end_ms)
           FROM waivers_drafts d
          WHERE d.doc = ?1 AND NOT EXISTS (SELECT 1 FROM waivers_versions v WHERE v.doc = d.doc AND v.n = d.n)
         ORDER BY 1 DESC",
        [doc],
    )?;
    Ok(rows
        .into_iter()
        .map(|(n, sha, body, meta)| {
            let m: Value = serde_json::from_str(&meta).unwrap_or(Value::Null);
            json!({"n": n, "sha256": sha, "body_md": body, "published_at": int(&m, "p").map(iso),
                   "valid_days": int(&m, "d"), "season_end": int(&m, "e").map(ending_at)})
        })
        .collect())
}

impl Waivers {
    /// Every document with its versions and unpublished drafts, newest first.
    pub fn admin_docs(&self) -> Result<Vec<Value>> {
        Ok(self.db.read(|c| {
            let docs: Vec<(String, String, String, bool)> = c.all(
                "SELECT id, slug, title, require_latest FROM waivers_docs ORDER BY created_ms, id",
                [],
            )?;
            let mut out = Vec::with_capacity(docs.len());
            for (id, slug, title, latest) in docs {
                let v = versions(c, &id)?;
                out.push(json!({"id": id, "slug": slug, "title": title,
                                "require_latest": latest, "versions": v}));
            }
            Ok(out)
        })?)
    }

    /// Signed copies of document `doc` (by id), newest first; `q` filters the dependent
    /// (case-insensitive substring), `exp` by expiry at now. At most 500 rows.
    pub fn signed_rows(&self, doc: &str, q: &str, exp: Expiring) -> Result<Vec<Value>> {
        let now = self.now();
        let (lo, hi) = match exp {
            Expiring::All => (i64::MIN, i64::MAX),
            Expiring::Soon => (now + 1, now + SOON_DAYS * DAY_MS),
            Expiring::Expired => (i64::MIN, now),
        };
        let like = format!("%{}%", q.trim().replace(['%', '_', '\\'], ""));
        let rows: Vec<(String, String, String, String)> = self.db.read(|c| {
            c.all(
                "SELECT s.id, s.dependent_id, s.typed_name, json_object('n', s.n, 's', s.signed_ms,
                   'x', s.expires_ms, 'r', EXISTS (SELECT 1 FROM waivers_revocations r WHERE r.signature = s.id))
                 FROM waivers_signatures s
                 WHERE s.doc = ?1 AND s.dependent_id LIKE ?2 AND s.expires_ms BETWEEN ?3 AND ?4
                 ORDER BY s.signed_ms DESC, s.id DESC LIMIT 500",
                params![doc, like, lo, hi],
            )
        })?;
        Ok(rows
            .into_iter()
            .map(|(id, dep, name, meta)| {
                let m: Value = serde_json::from_str(&meta).unwrap_or(Value::Null);
                let at = |k| int(&m, k).map(iso);
                json!({"id": id, "dependent": dep, "signer": name, "version": int(&m, "n"),
                       "signed_at": at("s"), "expires_at": at("x"), "revoked": int(&m, "r") == Some(1)})
            })
            .collect())
    }
}
