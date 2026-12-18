//! Agent feed staging (W7-03): ingest writes only `dantalion_staging`; a person
//! ([`Staging::promote`]) or a rule ([`Staging::promote_where`]) moves rows into the
//! archive, or [`Staging::reject`] marks them. Decided rows are kept, never deleted.

use lilith_store::{params, Conn};
use serde::Serialize;
use serde_json::{json, Value};

use crate::ingest::{self, Checked};
use crate::item::RawItem;
use crate::{archive, Archive, Error, Result};

/// What one ingest call did: staged row seqs and per-item refusals (index, reason).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ingested {
    pub staged: Vec<i64>,
    pub refused: Vec<(usize, String)>,
}

/// The staging area over the archive's handle.
#[derive(Debug, Clone)]
pub struct Staging(pub Archive);

pub(crate) fn payload(c: &Checked) -> String {
    let i = &c.item;
    json!({"id": i.id, "kind": i.kind.as_str(), "community": i.community, "thread": i.thread,
        "parent": i.parent, "title": i.title, "body": i.body, "score": i.score,
        "created": i.created, "author_hash": c.author_hash})
    .to_string()
}

pub(crate) const STAGE: &str =
    "INSERT INTO dantalion_staging (item_id, staged_by, payload, staged_at)
    VALUES (?1, ?2, ?3, ?4) RETURNING seq";
/// Undecided rows one token may hold, and rows it may stage per minute (review G1).
pub const MAX_BACKLOG: i64 = 5_000;
pub const MAX_PER_MINUTE: i64 = 1_000;
const LOAD: &str = "SELECT COUNT(*) FILTER (WHERE status = 'staged'),
    COUNT(*) FILTER (WHERE staged_at > ?2) FROM dantalion_staging WHERE staged_by = ?1";
const PENDING: &str =
    "SELECT seq, payload FROM dantalion_staging WHERE status = 'staged' ORDER BY seq";
const DECIDE: &str = "UPDATE dantalion_staging SET status = ?2, reason = ?3, decided_at = ?4,
    decided_by = ?5 WHERE seq = ?1 AND status = 'staged'";

/// Promote staged row `seq` (payload `p`) into the archive, in the caller's transaction.
fn promote_one(c: &Conn<'_>, seq: i64, p: &str, by: &str, now: i64) -> lilith_store::Result<bool> {
    let v: Value = serde_json::from_str(p).unwrap_or_default();
    let Some(item) = RawItem::from_json(&v, None, "") else {
        return Ok(false);
    };
    if c.execute(DECIDE, params![seq, "promoted", "", now, by])? == 0 {
        return Ok(false);
    }
    archive::put(
        c,
        &format!("staging:{by}"),
        now,
        std::slice::from_ref(&item),
    )?;
    let hash = v.get("author_hash").and_then(Value::as_str);
    let q = "UPDATE dantalion_items SET author_hash = ?2 WHERE id = ?1";
    c.execute(q, params![item.id, hash])?;
    Ok(true)
}

impl Staging {
    /// Stage a request body from `by` (`agent:<token id>`); nothing reaches the archive.
    pub fn ingest(&self, by: &str, body: &str) -> Result<Ingested> {
        let checked = ingest::parse(body).map_err(Error::Invalid)?;
        let now = self.0.now();
        let mut out = Ingested {
            staged: vec![],
            refused: vec![],
        };
        let n = checked.iter().filter(|r| r.is_ok()).count() as i64;
        let busy = self.0.store.write(|c| {
            let (held, recent) = c.one::<(i64, i64)>(LOAD, params![by, now - 60_000])?;
            if held + n > MAX_BACKLOG {
                return Ok(Some(format!(
                    "{held} rows await review (cap {MAX_BACKLOG})"
                )));
            }
            if recent + n > MAX_PER_MINUTE {
                return Ok(Some(format!("over {MAX_PER_MINUTE} rows a minute")));
            }
            for (n, r) in checked.iter().enumerate() {
                match r {
                    Ok(ok) => {
                        let p = params![ok.item.id, by, payload(ok), now];
                        out.staged.push(c.one::<(i64,)>(STAGE, p)?.0);
                    }
                    Err(e) => out.refused.push((n, e.clone())),
                }
            }
            Ok(None)
        })?;
        busy.map_or(Ok(out), |m| Err(Error::Busy(m)))
    }

    /// Staged rows, oldest first: (seq, item as stored).
    pub fn pending(&self) -> Result<Vec<(i64, RawItem)>> {
        let rows: Vec<(i64, String)> = self.0.store.read(|c| c.all(PENDING, ()))?;
        let item = |(s, p): &(i64, String)| {
            let v: Value = serde_json::from_str(p).ok()?;
            Some((*s, RawItem::from_json(&v, None, "")?))
        };
        Ok(rows.iter().filter_map(item).collect())
    }

    /// A person promotes these staged rows; the number promoted.
    pub fn promote(&self, seqs: &[i64], by: &str) -> Result<usize> {
        let now = self.0.now();
        let q = "SELECT payload FROM dantalion_staging WHERE seq = ?1 AND status = 'staged'";
        Ok(self.0.store.write(|c| {
            let mut n = 0;
            for s in seqs {
                if let Some((p,)) = c.opt::<(String,)>(q, [s])? {
                    n += usize::from(promote_one(c, *s, &p, by, now)?);
                }
            }
            Ok(n)
        })?)
    }

    /// A rule promotes every staged row it accepts (`by` names the rule).
    pub fn promote_where(&self, by: &str, rule: impl Fn(&RawItem) -> bool) -> Result<usize> {
        let keep: Vec<i64> = self
            .pending()?
            .into_iter()
            .filter(|(_, i)| rule(i))
            .map(|(s, _)| s)
            .collect();
        self.promote(&keep, by)
    }

    /// Mark staged rows rejected (kept, never promoted later); the number marked.
    pub fn reject(&self, seqs: &[i64], by: &str, reason: &str) -> Result<usize> {
        let (now, reason): (i64, String) = (self.0.now(), reason.chars().take(200).collect());
        Ok(self.0.store.write(|c| {
            seqs.iter().try_fold(0, |n, s| {
                Ok(n + c.execute(DECIDE, params![s, "rejected", reason, now, by])?)
            })
        })?)
    }
}
