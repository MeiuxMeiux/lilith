//! The review lock: one editor reviews a pending story at a time. A lock expires on its
//! own ([`LOCK_MS`]); the holder may renew or release it (release = expire now, the
//! row stays). Anyone else gets [`Error::Locked`] with the holder and expiry (409).

use lilith_store::{params, Conn};
use serde::Serialize;

use crate::desk::{story_in, Desk};
use crate::error::{Error, Result};
use crate::model::{State, REVIEW};

/// How long a review lock lasts without renewal.
pub const LOCK_MS: i64 = 15 * 60 * 1000;

/// A held lock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lock {
    pub holder: String,
    pub expires_at: i64,
}

/// The live lock on `story`, if any.
pub(crate) fn live(c: &Conn<'_>, story: &str, now: i64) -> Result<Option<Lock>> {
    let q = "SELECT holder, expires_at FROM desk_locks WHERE story_id = ?1 AND expires_at > ?2";
    let row = c.opt::<(String, i64)>(q, params![story, now])?;
    Ok(row.map(|(holder, expires_at)| Lock { holder, expires_at }))
}

/// Refuse when someone other than `actor` holds a live lock on `story`.
pub(crate) fn free_for(c: &Conn<'_>, story: &str, actor: &str, now: i64) -> Result<()> {
    match live(c, story, now)? {
        Some(l) if l.holder != actor => Err(Error::Locked {
            holder: l.holder,
            expires_at: l.expires_at,
        }),
        _ => Ok(()),
    }
}

impl Desk {
    /// Take (or renew) the review lock on a pending story (`desk.review`).
    pub fn lock(&self, actor: &str, id: &str) -> Result<Lock> {
        self.need(actor, REVIEW)?;
        let now = self.now();
        let expires_at = now + LOCK_MS;
        self.write(|c| {
            let s = story_in(c, id)?;
            if s.state != State::Pending {
                return Err(Error::Bad(format!(
                    "only pending stories are reviewed, this one is {}",
                    s.state
                )));
            }
            free_for(c, id, actor, now)?;
            c.execute(
                "INSERT INTO desk_locks (story_id, holder, expires_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (story_id) DO UPDATE SET holder = ?2, expires_at = ?3",
                params![id, actor, expires_at],
            )?;
            self.note(c, id, "pending", "lock", actor, "")?;
            Ok(Lock {
                holder: actor.into(),
                expires_at,
            })
        })
    }

    /// Release `actor`'s lock (it expires now). Releasing nothing is fine.
    pub fn unlock(&self, actor: &str, id: &str) -> Result<()> {
        self.need(actor, REVIEW)?;
        let now = self.now();
        self.write(|c| {
            let s = story_in(c, id)?;
            free_for(c, id, actor, now)?;
            let q = "UPDATE desk_locks SET expires_at = ?3 WHERE story_id = ?1 AND holder = ?2 AND expires_at > ?3";
            if c.execute(q, params![id, actor, now])? > 0 {
                self.note(c, id, s.state.as_str(), "unlock", actor, "")?;
            }
            Ok(())
        })
    }

    /// The live lock on a story, if any (`desk.view`).
    pub fn lock_of(&self, actor: &str, id: &str) -> Result<Option<Lock>> {
        self.need(actor, crate::model::VIEW)?;
        let now = self.now();
        self.store.read(|c| Ok(live(c, id, now)))?
    }
}
