//! Plugin-wide config in `community_settings`, read live: the depth limit and the edit
//! window. No row = the default; setting a value upserts, nothing is deleted.

use lilith_store::{params, Conn};

use super::{Comments, Error, Result};

/// Deepest comment level by default (top-level comments are depth 1).
pub const DEFAULT_DEPTH: u32 = 5;
/// Edit window by default: 15 minutes.
pub const DEFAULT_EDIT_MS: i64 = 15 * 60_000;
/// Hard bounds an admin can set.
const MAX_DEPTH: u32 = 32;
const MAX_EDIT_MS: i64 = 7 * 24 * 60 * 60_000;

const DEPTH: &str = "comments.depth";
const EDIT: &str = "comments.edit_ms";

fn get(c: &Conn<'_>, key: &str) -> Result<Option<i64>> {
    let v: Option<(String,)> = c.opt(
        "SELECT value FROM community_settings WHERE key = ?1",
        params![key],
    )?;
    Ok(v.and_then(|(s,)| s.parse().ok()))
}

pub(super) fn depth_in(c: &Conn<'_>) -> Result<u32> {
    Ok(get(c, DEPTH)?
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| (1..=MAX_DEPTH).contains(v))
        .unwrap_or(DEFAULT_DEPTH))
}

pub(super) fn edit_ms_in(c: &Conn<'_>) -> Result<i64> {
    Ok(get(c, EDIT)?
        .filter(|v| (0..=MAX_EDIT_MS).contains(v))
        .unwrap_or(DEFAULT_EDIT_MS))
}

impl Comments {
    /// The live depth limit.
    pub fn depth_limit(&self) -> Result<u32> {
        self.read(depth_in)
    }

    /// Set the depth limit (1..=32; admin, host checks the permission). Existing
    /// deeper comments stay where they are; new replies follow the new limit.
    pub fn set_depth_limit(&self, n: u32) -> Result<()> {
        if !(1..=MAX_DEPTH).contains(&n) {
            return Err(Error::Bad("depth limit out of range"));
        }
        self.put(DEPTH, i64::from(n))
    }

    /// The live edit window in milliseconds.
    pub fn edit_window_ms(&self) -> Result<i64> {
        self.read(edit_ms_in)
    }

    /// Set the edit window (0 = no edits, up to 7 days).
    pub fn set_edit_window_ms(&self, ms: i64) -> Result<()> {
        if !(0..=MAX_EDIT_MS).contains(&ms) {
            return Err(Error::Bad("edit window out of range"));
        }
        self.put(EDIT, ms)
    }

    fn put(&self, key: &str, v: i64) -> Result<()> {
        self.write(|c| {
            c.execute(
                "INSERT INTO community_settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                params![key, v.to_string()],
            )?;
            Ok(())
        })
    }
}
