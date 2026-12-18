//! Digest run (host-scheduled). Picks rows queued for a digest (digest = 1, which only
//! a consenting member's rows ever get), still unread and not yet sent, re-checks the
//! member live (active member, mode still digest, consent still confirmed) and hands
//! each member's items to the [`DigestSink`]. A successful send stamps digested_at;
//! a failure leaves the items pending. No sink wired = nothing to do, nothing marked.

use std::collections::BTreeMap;

use lilith_store::params;

use super::prefs::mode_in;
use super::{unpack, Notification, Notify, Pref, COLS};
use crate::comments::Result;

/// Most items in one member's digest.
pub const DIGEST_MAX: u32 = 50;

impl Notify {
    /// Send pending digests; returns how many members got one.
    pub fn run_digest(&self) -> Result<usize> {
        let Some(sink) = self.sink.clone() else {
            return Ok(0);
        };
        let sql = format!(
            "SELECT member_id, {COLS} FROM community_notifications
             WHERE digest = 1 AND digested_at IS NULL AND read_at IS NULL
             ORDER BY member_id, created_at, id"
        );
        let rows: Vec<(String, String)> = self.comments.read(|c| Ok(c.all(&sql, [])?))?;
        let mut per: BTreeMap<String, Vec<(String,)>> = BTreeMap::new();
        for (m, j) in rows {
            per.entry(m).or_default().push((j,));
        }
        let mut sent = 0;
        for (member, rows) in per {
            if !(self.comments.ports.is_member)(&member) {
                continue;
            }
            let (mode, consent) = self.comments.read(|c| mode_in(c, &member))?;
            if mode != Pref::Digest || !consent {
                continue;
            }
            let mut items: Vec<Notification> = unpack(rows)?;
            items.truncate(DIGEST_MAX as usize);
            if sink.send(&member, &items).is_err() {
                continue;
            }
            let now = self.comments.now();
            self.comments.write(|c| {
                for n in &items {
                    c.execute(
                        "UPDATE community_notifications SET digested_at = ?2
                         WHERE id = ?1 AND digested_at IS NULL",
                        params![n.id, now],
                    )?;
                }
                Ok(())
            })?;
            sent += 1;
        }
        Ok(sent)
    }
}
