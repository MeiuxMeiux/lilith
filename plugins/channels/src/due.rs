//! A due outbox row as the worker reads it, and the claim statements.

use lilith_store::{FromRow, Row};

pub(crate) struct Due {
    pub(crate) id: i64,
    pub(crate) channel: String,
    pub(crate) to: Vec<u8>,
    pub(crate) group: bool,
    pub(crate) body: Vec<u8>,
    pub(crate) parts: i64,
    pub(crate) attempts: i64,
}

impl FromRow for Due {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            channel: r.get(1)?,
            to: r.get(2)?,
            group: r.get(3)?,
            body: r.get(4)?,
            parts: r.get(5)?,
            attempts: r.get(6)?,
        })
    }
}
pub(crate) const DUE: &str =
    "SELECT id, channel, to_sealed, to_group, body_sealed, parts_sent, attempts
    FROM channels_outbox WHERE status = 'queued' AND due_ms <= ?1 ORDER BY due_ms, id LIMIT ?2";
pub(crate) const CLAIM: &str = "UPDATE channels_outbox SET status = 'sending', updated_ms = ?2
    WHERE id = ?1 AND status = 'queued'";
