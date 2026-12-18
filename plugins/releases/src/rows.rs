//! Row types and the small SQL helpers the shelf shares (load one release, read a
//! channel's head, append to the pointer log).

use lilith_store::Conn;
use rusqlite::Row;

use crate::model::{Artifact, Release, CHANNELS};
use crate::{Error, Result};

struct Head(i64, String, String, String, i64);

impl lilith_store::FromRow for Head {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
    }
}

impl lilith_store::FromRow for Artifact {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        let size: i64 = r.get(3)?;
        Ok(Self {
            os: r.get(0)?,
            arch: r.get(1)?,
            file_name: r.get(2)?,
            size: u64::try_from(size).unwrap_or(0),
            sha256: r.get(4)?,
        })
    }
}

pub(crate) fn channel_ok(ch: &str) -> Result<()> {
    CHANNELS
        .contains(&ch)
        .then_some(())
        .ok_or(Error::Bad("channel"))
}

pub(crate) fn load(c: &Conn<'_>, id: i64) -> Result<Option<Release>> {
    let sql =
        "SELECT id, channel, version, notes, created_at FROM releases_manifests WHERE id = ?1";
    let Some(Head(id, channel, version, notes, created_at)) = c.opt::<Head>(sql, [id])? else {
        return Ok(None);
    };
    let artifacts = c.all(
        "SELECT os, arch, file_name, size, sha256 FROM releases_artifacts
         WHERE manifest_id = ?1 ORDER BY os, arch",
        [id],
    )?;
    Ok(Some(Release {
        id,
        channel,
        version,
        notes,
        created_at,
        artifacts,
    }))
}

pub(crate) fn head(c: &Conn<'_>, ch: &str) -> Result<Option<i64>> {
    let sql =
        "SELECT manifest_id FROM releases_pointer WHERE channel = ?1 ORDER BY seq DESC LIMIT 1";
    Ok(c.opt::<(i64,)>(sql, [ch])?.map(|r| r.0))
}

pub(crate) fn append(c: &Conn<'_>, ch: &str, id: i64, at: i64, by: &str, why: &str) -> Result<()> {
    c.execute(
        "INSERT INTO releases_pointer (channel, manifest_id, at, by, why) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![ch, id, at, by, why],
    )?;
    Ok(())
}
