//! The shelf: publish a release, point a channel at one, roll back, read what a channel
//! serves. Every write goes through the walled `releases_` handle; manifests are never
//! rewritten and the pointer log is append-only (the newest row per channel wins).

use crate::model::{NewRelease, Release};
use crate::rows::{append, channel_ok, head, load};
use crate::{Error, Result, Shelf};

impl Shelf {
    /// Store `r` as a NEW manifest and point its channel at it. A version already on the
    /// channel is refused (manifests are frozen once published).
    pub fn publish(&self, r: &NewRelease, by: &str) -> Result<Release> {
        r.check()?;
        let now = (self.clock)();
        self.write(|c| {
            let dup = "SELECT id FROM releases_manifests WHERE channel = ?1 AND version = ?2";
            if c.opt::<(i64,)>(dup, [&r.channel, &r.version])?.is_some() {
                return Err(Error::Exists);
            }
            c.execute(
                "INSERT INTO releases_manifests (channel, version, notes, created_at, created_by)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![r.channel, r.version, r.notes, now, by],
            )?;
            let (id,) = c.one::<(i64,)>(dup, [&r.channel, &r.version])?;
            for a in &r.artifacts {
                c.execute(
                    "INSERT INTO releases_artifacts (manifest_id, os, arch, file_name, size, sha256)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    rusqlite::params![id, a.os, a.arch, a.file_name, a.size as i64, a.sha256],
                )?;
            }
            append(c, &r.channel, id, now, by, "publish")?;
            load(c, id)?.ok_or(Error::NoRelease)
        })
    }

    /// The release a channel serves right now, if any.
    pub fn current(&self, ch: &str) -> Result<Option<Release>> {
        channel_ok(ch)?;
        self.read(|c| match head(c, ch)? {
            Some(id) => load(c, id),
            None => Ok(None),
        })
    }

    /// One stored release by id.
    pub fn release(&self, id: i64) -> Result<Option<Release>> {
        self.read(|c| load(c, id))
    }

    /// Every release on a channel, newest first (admin view).
    pub fn list(&self, ch: &str) -> Result<Vec<Release>> {
        channel_ok(ch)?;
        self.read(|c| {
            let ids = c.all::<(i64,)>(
                "SELECT id FROM releases_manifests WHERE channel = ?1 ORDER BY id DESC",
                [ch],
            )?;
            ids.into_iter()
                .filter_map(|(id,)| load(c, id).transpose())
                .collect()
        })
    }

    /// Point `ch` at an existing manifest of that channel (appends to the log).
    pub fn point(&self, ch: &str, id: i64, by: &str) -> Result<Release> {
        channel_ok(ch)?;
        let now = (self.clock)();
        self.write(|c| {
            let r = load(c, id)?
                .filter(|r| r.channel == ch)
                .ok_or(Error::NoRelease)?;
            append(c, ch, id, now, by, "point")?;
            Ok(r)
        })
    }

    /// Point `ch` at the manifest published before the one it serves now. Repeated
    /// rollbacks walk further back; with nothing older it is [`Error::NoRelease`].
    pub fn rollback(&self, ch: &str, by: &str) -> Result<Release> {
        channel_ok(ch)?;
        let now = (self.clock)();
        self.write(|c| {
            let cur = head(c, ch)?.ok_or(Error::NoRelease)?;
            let prev = c.opt::<(i64,)>(
                "SELECT id FROM releases_manifests WHERE channel = ?1 AND id < ?2
                 ORDER BY id DESC LIMIT 1",
                rusqlite::params![ch, cur],
            )?;
            let (id,) = prev.ok_or(Error::NoRelease)?;
            append(c, ch, id, now, by, "rollback")?;
            load(c, id)?.ok_or(Error::NoRelease)
        })
    }

    /// The pointer log of a channel, oldest first: `(manifest id, why, by)`.
    pub fn history(&self, ch: &str) -> Result<Vec<(i64, String, String)>> {
        channel_ok(ch)?;
        self.read(|c| {
            Ok(c.all(
                "SELECT manifest_id, why, by FROM releases_pointer WHERE channel = ?1 ORDER BY seq",
                [ch],
            )?)
        })
    }
}
