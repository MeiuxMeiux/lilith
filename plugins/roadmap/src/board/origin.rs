//! Requests filed from another plugin's record (DS-49: a ticket of kind idea). The
//! origin key (`<plugin>:<id>`, 1-80 safe ASCII) maps to one item, so filing twice
//! returns the first item; the link is never removed.

use lilith_store::params;

use super::{Board, Error, Result};

/// Longest origin key.
pub const MAX_ORIGIN: usize = 80;

/// A request's link: its item, the item's status and visibility, and live votes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linked {
    pub item: String,
    pub status: String,
    pub public: bool,
    pub votes: i64,
    /// True only when this call made the request.
    pub created: bool,
}

fn origin_ok(o: &str) -> bool {
    (3..=MAX_ORIGIN).contains(&o.len())
        && o.split_once(':')
            .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty())
        && o.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_:.".contains(&b))
}

impl Board {
    /// The item linked to `origin`, with its live vote count, if any.
    pub fn linked(&self, origin: &str) -> Result<Option<Linked>> {
        let item: Option<(String,)> = self.read(|c| {
            Ok(c.opt(
                "SELECT item_id FROM roadmap_origins WHERE origin = ?1",
                params![origin],
            )?)
        })?;
        let Some((id,)) = item else { return Ok(None) };
        let it = self.item(&id)?;
        let votes = self.counts()?.get(&id).copied().unwrap_or(0);
        Ok(Some(Linked {
            item: id,
            status: it.status.as_str().into(),
            public: it.public,
            votes,
            created: false,
        }))
    }

    /// File a request for `origin` once (private, later); a second call returns the
    /// first link with `created: false`.
    pub fn request_from(
        &self,
        origin: &str,
        title: &str,
        body: &str,
        member_id: &str,
    ) -> Result<Linked> {
        if !origin_ok(origin) {
            return Err(Error::Bad("origin"));
        }
        if let Some(l) = self.linked(origin)? {
            return Ok(l);
        }
        let title = super::items::checked(title, body, member_id)?;
        let now = (self.clock)();
        let won = self.write(|c| {
            let seen: Option<(String,)> = c.opt(
                "SELECT item_id FROM roadmap_origins WHERE origin = ?1",
                params![origin],
            )?;
            if seen.is_some() {
                return Ok(false);
            }
            let iid = super::items::insert(c, title, body, member_id, now)?;
            c.execute(
                "INSERT INTO roadmap_origins (origin, item_id, created_at) VALUES (?1, ?2, ?3)",
                params![origin, iid, now],
            )?;
            Ok(true)
        })?;
        let mut l = self
            .linked(origin)?
            .ok_or_else(|| Error::NoItem(origin.into()))?;
        l.created = won;
        Ok(l)
    }
}
