//! The member's inbox: unread list, all (newest first) and mark-read. Mark-read sets
//! `read_at` once (first read wins); rows are never deleted. A member only ever sees
//! or marks their own rows; an unknown id and someone else's id answer the same.

use lilith_store::params;

use super::{unpack, Notification, Notify, COLS};
use crate::comments::{Error, Result};

/// Page size cap for inbox reads.
pub const MAX_PAGE: u32 = 100;

impl Notify {
    /// The member's unread notifications, newest first (live member check).
    pub fn unread(&self, member: &str) -> Result<Vec<Notification>> {
        self.list(member, true)
    }

    /// The member's notifications, read or not, newest first (up to [`MAX_PAGE`]).
    pub fn inbox(&self, member: &str) -> Result<Vec<Notification>> {
        self.list(member, false)
    }

    /// How many unread notifications the member has.
    pub fn unread_count(&self, member: &str) -> Result<i64> {
        self.member(member)?;
        self.comments.read(|c| {
            Ok(c.one::<(i64,)>(
                "SELECT COUNT(*) FROM community_notifications
                 WHERE member_id = ?1 AND read_at IS NULL",
                params![member],
            )?
            .0)
        })
    }

    fn list(&self, member: &str, unread: bool) -> Result<Vec<Notification>> {
        self.member(member)?;
        let sql = format!(
            "SELECT {COLS} FROM community_notifications
             WHERE member_id = ?1 AND (?2 = 0 OR read_at IS NULL)
             ORDER BY created_at DESC, id DESC LIMIT ?3"
        );
        let rows = self
            .comments
            .read(|c| Ok(c.all(&sql, params![member, i64::from(unread), MAX_PAGE])?))?;
        unpack(rows)
    }

    /// Mark one of the member's own notifications read; the row stays.
    pub fn mark_read(&self, member: &str, id: &str) -> Result<()> {
        self.member(member)?;
        let now = self.comments.now();
        self.comments.write(|c| {
            let mine: Option<(i64,)> = c.opt(
                "SELECT 1 FROM community_notifications WHERE id = ?1 AND member_id = ?2",
                params![id, member],
            )?;
            if mine.is_none() {
                return Err(Error::Forbidden);
            }
            c.execute(
                "UPDATE community_notifications SET read_at = COALESCE(read_at, ?3)
                 WHERE id = ?1 AND member_id = ?2",
                params![id, member, now],
            )?;
            Ok(())
        })
    }

    /// Mark all of the member's notifications read; returns how many changed.
    pub fn mark_all_read(&self, member: &str) -> Result<usize> {
        self.member(member)?;
        let now = self.comments.now();
        self.comments.write(|c| {
            Ok(c.execute(
                "UPDATE community_notifications SET read_at = ?2
                 WHERE member_id = ?1 AND read_at IS NULL",
                params![member, now],
            )?)
        })
    }
}
