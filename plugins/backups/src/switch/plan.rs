//! Building a [`SwitchPlan`]: both paths canonical, both sha256, and why (or whether)
//! the candidate counts as verified. Planning writes nothing.

use std::fs;
use std::path::{Path, PathBuf};

use lilith_storage::sha256_hex;
use lilith_store::params;

use super::apply::was_live;
use super::{SwitchPlan, Switcher, Verified};
use crate::restore::{integrity, verify};
use crate::{Error, Result};

/// sha256 (hex) of the whole file at `p`.
pub(super) fn file_sha(p: &Path) -> Result<String> {
    Ok(sha256_hex(&fs::read(p)?))
}

/// Canonical path that fits one pointer line (UTF-8, no tab or newline).
pub(super) fn line_path(p: &Path) -> Result<PathBuf> {
    let c = fs::canonicalize(p)?;
    match c.to_str() {
        Some(s) if !s.contains(['\t', '\n', '\r']) => Ok(c),
        _ => Err(Error::Switch(
            "path must be UTF-8 without tabs or newlines".into(),
        )),
    }
}

impl Switcher {
    /// Plan switching the live database to `candidate`. `run_id`, when given, is the
    /// backup run the file was restored from (checked by integrity + row counts); a
    /// file a `drill_ok` drill wrote, or a former live file, needs none.
    pub fn plan(&self, candidate: &Path, run_id: Option<&str>) -> Result<SwitchPlan> {
        let meta = fs::symlink_metadata(candidate)?;
        if !meta.file_type().is_file() {
            return Err(Error::Switch("candidate is not a regular file".into()));
        }
        let live = line_path(&self.live)?;
        let new = line_path(candidate)?;
        if new == live {
            return Err(Error::Switch("candidate is already the live file".into()));
        }
        let (verified, refusal) = match self.verification(candidate, &new, run_id) {
            Ok(v) => (Some(v), None),
            Err(e) => (None, Some(e.to_string())),
        };
        Ok(SwitchPlan {
            live_sha256: file_sha(&live)?,
            new_sha256: file_sha(&new)?,
            live,
            new,
            verified,
            refusal,
        })
    }

    fn verification(&self, given: &Path, new: &Path, run_id: Option<&str>) -> Result<Verified> {
        let (g, n) = (given.display().to_string(), new.display().to_string());
        let drill: Option<(String, String)> = self.store.read(|c| {
            c.opt(
                "SELECT id, run_id FROM backups_drills WHERE status = 'drill_ok'
                 AND run_id IS NOT NULL AND path IN (?1, ?2)
                 ORDER BY finished_at DESC, id DESC LIMIT 1",
                params![g, n],
            )
        })?;
        if let Some((drill_id, run_id)) = drill {
            verify(&self.store, &run_id, new)?;
            return Ok(Verified::Drill { drill_id, run_id });
        }
        if let Some(run_id) = run_id {
            verify(&self.store, run_id, new)?;
            return Ok(Verified::Checked {
                run_id: run_id.into(),
            });
        }
        if was_live(&self.pointer, new)? {
            integrity(new)?;
            return Ok(Verified::PreviouslyLive);
        }
        Err(Error::Unverified(
            "no drill_ok drill wrote it, no run given, and it was never live".into(),
        ))
    }
}
