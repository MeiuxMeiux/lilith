//! The outbox: the only way a message reaches a person. Callers enqueue a [`Reply`] for a
//! channel and peer; [`crate::Worker`] delivers due rows. Recipient and body are sealed by
//! the host's [`Seal`] port before they touch the database, and rows are never deleted.

use std::sync::Arc;

use lilith_store::{params, FromRow, PluginStore, Row};
use serde::Serialize;

use crate::contract::Peer;
use crate::render::Reply;
use crate::{Error, Result};

/// The host's sealer (lilith-vault in lilithd); the plugin never holds a key.
pub trait Seal: Send + Sync {
    fn seal(&self, plain: &[u8]) -> std::result::Result<Vec<u8>, String>;
    fn open(&self, sealed: &[u8]) -> std::result::Result<Vec<u8>, String>;
}

/// Milliseconds since the epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// One message to queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Msg {
    pub channel: String,
    pub to: Peer,
    pub reply: Reply,
    /// Hold back this long before the first attempt (0 = due now).
    pub delay_ms: i64,
}

/// A row as diagnostics see it: no recipient, no body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RowView {
    pub id: i64,
    pub channel: String,
    pub status: String,
    pub parts_sent: i64,
    pub attempts: i64,
    pub due_ms: i64,
    pub last_error: String,
    pub external_id: String,
}

/// Outbox handle over the host's walled `channels_` store.
#[derive(Clone)]
pub struct Outbox {
    pub(crate) store: PluginStore,
    pub(crate) seal: Arc<dyn Seal>,
    pub(crate) now: Clock,
}

impl std::fmt::Debug for Outbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Outbox").finish_non_exhaustive()
    }
}

impl FromRow for RowView {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            channel: r.get(1)?,
            status: r.get(2)?,
            parts_sent: r.get(3)?,
            attempts: r.get(4)?,
            due_ms: r.get(5)?,
            last_error: r.get(6)?,
            external_id: r.get(7)?,
        })
    }
}

const INSERT: &str = "INSERT INTO channels_outbox (channel, to_sealed, to_group, body_sealed,
    due_ms, created_ms, updated_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6) RETURNING id";

const VIEW: &str = "SELECT id, channel, status, parts_sent, attempts, due_ms, last_error,
    external_id FROM channels_outbox ORDER BY id";

impl Outbox {
    pub fn new(store: PluginStore, seal: Arc<dyn Seal>, now: Clock) -> Self {
        Self { store, seal, now }
    }

    /// Queue `m`; returns the row id. Empty text with no pictures, an empty channel or
    /// recipient, or a negative delay is refused before anything is written.
    pub fn enqueue(&self, m: &Msg) -> Result<i64> {
        let empty = m.reply.text.trim().is_empty() && m.reply.images.is_empty();
        if empty || m.channel.is_empty() || m.to.id.is_empty() || m.delay_ms < 0 {
            return Err(Error::Invalid(
                "message needs a channel, a recipient and text".into(),
            ));
        }
        let body = serde_json::to_vec(&m.reply).map_err(|e| Error::Invalid(e.to_string()))?;
        let to = self.seal.seal(m.to.id.as_bytes()).map_err(Error::Seal)?;
        let body = self.seal.seal(&body).map_err(Error::Seal)?;
        let now = (self.now)();
        let due = now.saturating_add(m.delay_ms);
        let p = params![m.channel, to, m.to.group, body, due, now];
        Ok(self.store.write(|c| c.one::<(i64,)>(INSERT, p))?.0)
    }

    /// Every row, oldest first, without recipient or body.
    pub fn rows(&self) -> Result<Vec<RowView>> {
        Ok(self.store.read(|c| c.all::<RowView>(VIEW, []))?)
    }

    /// After a crash, rows left `sending` go back to `queued`; `parts_sent` keeps the
    /// progress and the idem key stops a part from going out twice. Returns the count.
    pub fn recover(&self) -> Result<usize> {
        let now = (self.now)();
        let q = "UPDATE channels_outbox SET status = 'queued', updated_ms = ?1 WHERE status = 'sending'";
        Ok(self.store.write(|c| c.execute(q, params![now]))?)
    }

    pub(crate) fn open_row(&self, to: &[u8], body: &[u8]) -> Result<(String, Reply)> {
        let to = self.seal.open(to).map_err(Error::Seal)?;
        let to = String::from_utf8(to).map_err(|_| Error::Seal("recipient not utf-8".into()))?;
        let body = self.seal.open(body).map_err(Error::Seal)?;
        let reply = serde_json::from_slice(&body).map_err(|e| Error::Seal(e.to_string()))?;
        Ok((to, reply))
    }
}

impl Outbox {
    /// Put a held row back in the queue, due now (after the owner fixed the cause).
    pub fn release(&self, id: i64) -> Result<bool> {
        let now = (self.now)();
        let q = "UPDATE channels_outbox SET status = 'queued', due_ms = ?2, updated_ms = ?2
            WHERE id = ?1 AND status = 'held'";
        Ok(self.store.write(|c| c.execute(q, params![id, now]))? == 1)
    }
}
