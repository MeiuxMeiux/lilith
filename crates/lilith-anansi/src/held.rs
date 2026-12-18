//! The held inbox: spam is kept for review, never dropped. One additive table,
//! `held_submissions`; rows are only inserted and later marked reviewed, never deleted.

use crate::Verdict;
use lilith_store::{migrate::Migration, params, FromRow, Row, Store, Ulid};

/// Migration owner id for the Anansi tables.
pub const PLUGIN: &str = "anansi";

const V1: &str = "CREATE TABLE IF NOT EXISTS held_submissions (
    id TEXT PRIMARY KEY NOT NULL,
    route TEXT NOT NULL,
    verdict TEXT NOT NULL,
    score INTEGER NOT NULL,
    reason TEXT NOT NULL,
    body BLOB NOT NULL,
    held_ms INTEGER NOT NULL,
    reviewed_ms INTEGER,
    decision TEXT
);
CREATE INDEX IF NOT EXISTS held_submissions_open ON held_submissions (reviewed_ms, held_ms);";

/// The Anansi migrations (additive).
pub fn migrations() -> Result<Vec<Migration>, lilith_store::migrate::Error> {
    Ok(vec![Migration::new(PLUGIN, 1, V1)?])
}

/// One held submission. `reason` is `score` or `blocklist`, never a field or a term.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldRow {
    /// Row id (ULID).
    pub id: String,
    /// Route path the form was posted to.
    pub route: String,
    /// `spam` (or another verdict a caller chose to hold).
    pub verdict: String,
    /// Score points.
    pub score: i64,
    /// Why it was held.
    pub reason: String,
    /// The raw form body, as submitted.
    pub body: Vec<u8>,
    /// When it was held (ms).
    pub held_ms: i64,
}

/// Writes to and reads from the held inbox.
#[derive(Debug, Clone)]
pub struct Held(Store);

impl Held {
    /// Held inbox on `store` (migrations already run).
    pub fn new(store: Store) -> Self {
        Self(store)
    }

    /// Keep one submission for review; returns its id.
    pub fn hold(
        &self,
        route: &str,
        verdict: Verdict,
        score: u32,
        reason: &str,
        body: &[u8],
        now_ms: u64,
    ) -> Result<String, crate::Error> {
        let id = Ulid::new().to_string();
        let now = i64::try_from(now_ms).unwrap_or(i64::MAX);
        self.0.write(|c| {
            c.execute(
                "INSERT INTO held_submissions (id, route, verdict, score, reason, body, held_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, route, verdict.as_str(), score, reason, body, now],
            )
        })?;
        Ok(id)
    }

    /// Unreviewed rows, oldest first, at most `limit`.
    pub fn open(&self, limit: u32) -> Result<Vec<HeldRow>, crate::Error> {
        Ok(self.0.read(|c| {
            c.all::<HeldRow>(
                "SELECT id, route, verdict, score, reason, body, held_ms FROM held_submissions
                 WHERE reviewed_ms IS NULL ORDER BY held_ms, id LIMIT ?1",
                params![limit],
            )
        })?)
    }

    /// One row by id, reviewed or not.
    pub fn get(&self, id: &str) -> Result<Option<HeldRow>, crate::Error> {
        let rows = self.0.read(|c| {
            c.all::<HeldRow>(
                "SELECT id, route, verdict, score, reason, body, held_ms FROM held_submissions
                 WHERE id = ?1",
                params![id],
            )
        })?;
        Ok(rows.into_iter().next())
    }

    /// Mark an open row reviewed with `decision` (`released` or `discarded`); the row is
    /// kept. False when it was already reviewed or does not exist (nothing changed).
    pub fn mark(&self, id: &str, decision: &str, now_ms: u64) -> Result<bool, crate::Error> {
        let now = i64::try_from(now_ms).unwrap_or(i64::MAX);
        let n = self.0.write(|c| {
            c.execute(
                "UPDATE held_submissions SET reviewed_ms = ?2, decision = ?3
                 WHERE id = ?1 AND reviewed_ms IS NULL",
                params![id, now, decision],
            )
        })?;
        Ok(n == 1)
    }
}

impl FromRow for HeldRow {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            route: r.get(1)?,
            verdict: r.get(2)?,
            score: r.get(3)?,
            reason: r.get(4)?,
            body: r.get(5)?,
            held_ms: r.get(6)?,
        })
    }
}
