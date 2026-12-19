//! Read shapes for the clients registry (Y16-01). A client is its newest revision; the
//! revision list is the activity timeline. Admin API only: never in a lease or a page.

use lilith_store::{FromRow, Row};
use serde::Serialize;

/// One client as the owner's list shows it. Times are unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClientRow {
    pub client_id: String,
    pub name: String,
    pub plan: String,
    pub skin: String,
    pub brand: String,
    /// A vault slot name, never a value.
    pub keys_slot: String,
    pub channel: String,
    /// The linked licence key's public id, if any.
    pub key_id: Option<String>,
    /// "none" | "active" | "expired" | "revoked".
    pub licence: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// `?1` = now. Newest revision per client, plus its licence state.
macro_rules! clients {
    ($tail:literal) => {
        concat!(
            "SELECT c.client_id, r.name, r.plan, r.skin, r.brand, r.keys_slot, r.channel, \
             r.key_id, CASE WHEN r.key_id IS NULL THEN 'none' \
             WHEN EXISTS (SELECT 1 FROM licensing_revocations v WHERE v.key_id = r.key_id) \
             THEN 'revoked' \
             WHEN (SELECT k.expires FROM licensing_keys k WHERE k.key_id = r.key_id) < ?1 \
             THEN 'expired' ELSE 'active' END, \
             c.created_at, r.created_at \
             FROM licensing_clients c JOIN licensing_client_revs r ON r.id = \
             (SELECT MAX(x.id) FROM licensing_client_revs x WHERE x.client_id = c.client_id) ",
            $tail
        )
    };
}
pub(crate) const LIST: &str = clients!("ORDER BY c.created_at DESC, c.rowid DESC");
pub(crate) const ONE: &str = clients!("WHERE c.client_id = ?2");

impl FromRow for ClientRow {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            client_id: r.get(0)?,
            name: r.get(1)?,
            plan: r.get(2)?,
            skin: r.get(3)?,
            brand: r.get(4)?,
            keys_slot: r.get(5)?,
            channel: r.get(6)?,
            key_id: r.get(7)?,
            licence: r.get(8)?,
            created_at: r.get(9)?,
            updated_at: r.get(10)?,
        })
    }
}

/// One revision, oldest first when read for the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rev {
    pub fields: [(&'static str, String); 7],
    pub actor: String,
    pub at: i64,
}

pub(crate) const REVS: &str = "SELECT name, plan, skin, brand, keys_slot, channel, \
     COALESCE(key_id, ''), actor, created_at FROM licensing_client_revs \
     WHERE client_id = ?1 ORDER BY id LIMIT 500";

impl FromRow for Rev {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            fields: [
                ("name", r.get(0)?),
                ("plan", r.get(1)?),
                ("skin", r.get(2)?),
                ("brand", r.get(3)?),
                ("keys_slot", r.get(4)?),
                ("channel", r.get(5)?),
                ("licence", r.get(6)?),
            ],
            actor: r.get(7)?,
            at: r.get(8)?,
        })
    }
}

/// One timeline entry: what changed, who, when. Newest first in the API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Activity {
    /// "created" | "edited".
    pub action: String,
    /// Field names that changed (every set field on "created").
    pub changed: Vec<String>,
    pub actor: String,
    pub at: i64,
}

/// Revisions (oldest first) to a timeline (newest first).
pub(crate) fn timeline(revs: &[Rev]) -> Vec<Activity> {
    let mut out: Vec<Activity> = Vec::with_capacity(revs.len());
    for (i, rev) in revs.iter().enumerate() {
        let changed = rev
            .fields
            .iter()
            .enumerate()
            .filter(|(j, (_, v))| match i {
                0 => !v.is_empty(),
                _ => revs[i - 1].fields[*j].1 != *v,
            })
            .map(|(_, (k, _))| (*k).to_string())
            .collect();
        let action = if i == 0 { "created" } else { "edited" };
        out.push(Activity {
            action: action.into(),
            changed,
            actor: rev.actor.clone(),
            at: rev.at,
        });
    }
    out.reverse();
    out
}
