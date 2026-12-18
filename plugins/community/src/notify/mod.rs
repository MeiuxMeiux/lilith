//! Notifications and digests (card N7-08). A reply notifies the parent's author, an
//! `@mention` (already resolved to an existing member id from the block model at post
//! time, never raw HTML) notifies the mentioned member. One row per (member, comment,
//! kind), so re-delivery after an edit or an approval never duplicates; nobody is
//! notified about their own comment. Held, hidden, shadow or deleted comments and
//! banned or shadow-limited authors notify nobody; held content notifies once approved.
//!
//! Prefs per member: off, in-site (default) or in-site+digest. A digest is only queued
//! for a member who confirmed consent (flag + timestamp) and goes out through the
//! [`DigestSink`] port, which the mail plugin can implement later; with no sink wired,
//! in-site notifications work unchanged. Every member call is checked live (A2-09).

mod deliver;
mod digest;
mod inbox;
mod prefs;

use std::fmt;
use std::sync::Arc;

pub use prefs::{Pref, Prefs};

use lilith_store::{params, Conn};

use crate::comments::{Comments, Error, Result};

/// Why a member was notified (column `kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Reply,
    Mention,
}

impl Kind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Reply => "reply",
            Self::Mention => "mention",
        }
    }
}

/// One notification as the member (or a digest) sees it. No body is copied: the
/// comment is rendered through the normal per-viewer read path.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Notification {
    pub id: String,
    pub kind: Kind,
    pub comment_id: String,
    pub node_id: String,
    pub actor_id: String,
    pub created_at: i64,
    pub read_at: Option<i64>,
}

/// The digest port. The mail plugin implements it later; community never depends on
/// mail. `send` gets one member and their pending items; `Err` leaves them pending.
pub trait DigestSink: Send + Sync {
    fn send(&self, member: &str, items: &[Notification]) -> std::result::Result<(), String>;
}

/// The notifications handle over the host's [`Comments`]. Cheap to clone.
#[derive(Clone)]
pub struct Notify {
    comments: Comments,
    sink: Option<Arc<dyn DigestSink>>,
}

impl fmt::Debug for Notify {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Notify")
            .field("digest", &self.sink.is_some())
            .finish_non_exhaustive()
    }
}

impl Notify {
    /// Notifications over `comments`, in-site only (no digest sink).
    pub fn new(comments: Comments) -> Self {
        Self {
            comments,
            sink: None,
        }
    }

    /// Wire a digest sink (e.g. the mail plugin's implementation).
    pub fn with_digest(mut self, sink: Arc<dyn DigestSink>) -> Self {
        self.sink = Some(sink);
        self
    }

    /// The comments this handle wraps.
    pub fn comments(&self) -> &Comments {
        &self.comments
    }

    /// Live member check for a request (A2-09), every call.
    fn member(&self, who: &str) -> Result<()> {
        if who.is_empty() || !(self.comments.ports.is_member)(who) {
            return Err(Error::NotMember);
        }
        Ok(())
    }
}

/// Is a `kind` sanction ('ban' | 'shadow') on `member` in force at `now`? Same rule
/// as moderation: the newest row decides, in force while now < expires_at.
fn sanctioned(c: &Conn<'_>, member: &str, kind: &str, now: i64) -> Result<bool> {
    let row: Option<(i64, Option<i64>)> = c.opt(
        "SELECT active, expires_at FROM community_sanctions
         WHERE member_id = ?1 AND kind = ?2 ORDER BY created_at DESC, rowid DESC LIMIT 1",
        params![member, kind],
    )?;
    Ok(matches!(row, Some((1, exp)) if exp.is_none_or(|e| now < e)))
}

/// Packed wide read of notifications (store tuples stop at four columns).
const COLS: &str = "json_array(id, kind, comment_id, node_id, actor_id, created_at, read_at)";

type Packed = (String, String, String, String, String, i64, Option<i64>);

fn unpack(rows: Vec<(String,)>) -> Result<Vec<Notification>> {
    rows.into_iter()
        .map(|(j,)| {
            let (id, kind, comment_id, node_id, actor_id, created_at, read_at): Packed =
                serde_json::from_str(&j).map_err(|_| Error::Bad("notification row"))?;
            let kind = serde_json::from_value(serde_json::Value::String(kind))
                .map_err(|_| Error::Bad("notification kind"))?;
            Ok(Notification {
                id,
                kind,
                comment_id,
                node_id,
                actor_id,
                created_at,
                read_at,
            })
        })
        .collect()
}
