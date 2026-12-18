//! Hand edits and publishing. Edits are rows in `changelog_overrides` keyed by entry
//! id (text replacement and/or hidden), so regeneration cannot overwrite them. Once a
//! release is published its entries and overrides are frozen. The host wires these
//! behind its admin session (editor or above, live RBAC); no public route edits.

use lilith_store::params;

use super::{Changelog, Error, Result};
use crate::conv::MAX_TEXT;
use crate::release::UNRELEASED;

impl Changelog {
    fn open_release_of(&self, c: &lilith_store::Conn<'_>, entry: &str) -> Result<()> {
        let row: Option<(String, Option<i64>)> = c.opt(
            "SELECT e.release, r.published_at FROM changelog_entries e
             JOIN changelog_releases r ON r.version = e.release WHERE e.id = ?1",
            params![entry],
        )?;
        match row {
            None => Err(Error::NoEntry(entry.into())),
            Some((v, Some(_))) => Err(Error::Published(v)),
            Some(_) => Ok(()),
        }
    }

    /// Replace an entry's text (`None` restores the generated text).
    pub fn edit(&self, entry: &str, text: Option<&str>) -> Result<()> {
        let text = match text.map(str::trim) {
            Some(t) if t.is_empty() || t.chars().count() > MAX_TEXT => {
                return Err(Error::Bad("text"))
            }
            Some(t) if t.chars().any(char::is_control) => return Err(Error::Bad("text")),
            t => t,
        };
        let now = (self.clock)();
        self.write(|c| {
            self.open_release_of(c, entry)?;
            c.execute(
                "INSERT INTO changelog_overrides (entry_id, text, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT (entry_id) DO UPDATE SET text = excluded.text,
                   updated_at = excluded.updated_at",
                params![entry, text, now],
            )?;
            Ok(())
        })
    }

    /// Hide or show an entry in every output (the row is kept either way).
    pub fn hide(&self, entry: &str, hidden: bool) -> Result<()> {
        let now = (self.clock)();
        self.write(|c| {
            self.open_release_of(c, entry)?;
            c.execute(
                "INSERT INTO changelog_overrides (entry_id, hidden, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT (entry_id) DO UPDATE SET hidden = excluded.hidden,
                   updated_at = excluded.updated_at",
                params![entry, i64::from(hidden), now],
            )?;
            Ok(())
        })
    }

    /// Publish a release: it shows on the public page and feed and is frozen.
    /// Publishing twice is a no-op; `unreleased` cannot be published.
    pub fn publish(&self, version: &str) -> Result<()> {
        if version == UNRELEASED {
            return Err(Error::Bad("unreleased cannot be published"));
        }
        let now = (self.clock)();
        self.write(|c| {
            let n = c.execute(
                "UPDATE changelog_releases SET published_at = COALESCE(published_at, ?2)
                 WHERE version = ?1",
                params![version, now],
            )?;
            if n == 0 {
                return Err(Error::NoRelease(version.into()));
            }
            Ok(())
        })
    }
}
