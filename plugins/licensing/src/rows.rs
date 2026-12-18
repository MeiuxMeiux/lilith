//! Read shapes for the admin API. Neither selects `key_hash` or a sealed signer.

use lilith_store::{FromRow, Row};
use serde::Serialize;

/// One key as the owner's list shows it. Times are unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeyRow {
    pub key_id: String,
    pub label: String,
    pub product: String,
    pub plan: String,
    pub seats: u32,
    /// Devices whose lease or its grace window is still live.
    pub seats_used: u32,
    pub expires: i64,
    pub created_at: i64,
    pub revoked_at: Option<i64>,
    pub revoked_reason: Option<String>,
}

/// `?1` = now. The live rule is the seat rule of `issue::lease`.
macro_rules! keys {
    ($tail:literal) => {
        concat!(
            "SELECT k.key_id, \
             COALESCE((SELECT l.label FROM licensing_labels l WHERE l.key_id = k.key_id \
              ORDER BY l.id DESC LIMIT 1), ''), \
             k.product, k.plan, k.seats, \
             (SELECT COUNT(DISTINCT s.device) FROM licensing_leases s \
              WHERE s.key_id = k.key_id AND s.expires + s.grace_days * 86400 >= ?1), \
             k.expires, k.created_at, \
             (SELECT r.revoked_at FROM licensing_revocations r WHERE r.key_id = k.key_id \
              ORDER BY r.id LIMIT 1), \
             (SELECT r.reason FROM licensing_revocations r WHERE r.key_id = k.key_id \
              ORDER BY r.id LIMIT 1) \
             FROM licensing_keys k ",
            $tail
        )
    };
}
pub(crate) const LIST: &str = keys!("ORDER BY k.created_at DESC, k.rowid DESC");
pub(crate) const ONE: &str = keys!("WHERE k.key_id = ?2");

impl FromRow for KeyRow {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            key_id: r.get(0)?,
            label: r.get(1)?,
            product: r.get(2)?,
            plan: r.get(3)?,
            seats: r.get(4)?,
            seats_used: r.get(5)?,
            expires: r.get(6)?,
            created_at: r.get(7)?,
            revoked_at: r.get(8)?,
            revoked_reason: r.get(9)?,
        })
    }
}

/// One lease of a key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LeaseRow {
    pub device: String,
    pub issued: i64,
    pub expires: i64,
    pub grace_days: u32,
    /// Still holds a seat (lease or grace window).
    pub live: bool,
}

pub(crate) const LEASES: &str = "SELECT device, issued, expires, grace_days, \
     expires + grace_days * 86400 >= ?1 FROM licensing_leases WHERE key_id = ?2 \
     ORDER BY id DESC LIMIT 200";

impl FromRow for LeaseRow {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            device: r.get(0)?,
            issued: r.get(1)?,
            expires: r.get(2)?,
            grace_days: r.get(3)?,
            live: r.get(4)?,
        })
    }
}
