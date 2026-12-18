//! Applying a switch, and the pointer file. The pointer is append-only: one line per
//! switch, `at_ms \t id \t old_path \t new_path \t new_sha256 \n`; the newest complete
//! line names the file the host opens at next boot. No file is renamed, replaced or
//! removed here; the old database stays where it is.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use lilith_store::{params, Ulid};

use super::plan::{file_sha, line_path};
use super::{OwnerStepUp, SwitchAudit, SwitchChange, SwitchPlan, Switcher};
use crate::{Error, Result};

/// A recorded switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switched {
    pub id: String,
    pub old: PathBuf,
    pub new: PathBuf,
}

fn now_ms() -> i64 {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    i64::try_from(ms).unwrap_or(i64::MAX)
}

/// Complete lines of the pointer file, split into fields (missing file: none).
fn lines(pointer: &Path) -> Result<Vec<Vec<String>>> {
    let text = match fs::read_to_string(pointer) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let complete = text.rfind('\n').map_or("", |i| &text[..i]);
    Ok(complete
        .lines()
        .map(|l| l.split('\t').map(str::to_string).collect::<Vec<_>>())
        .filter(|f| f.len() == 5)
        .collect())
}

/// The file the host should open at boot: the newest switch's new path, or `None`
/// when no switch was ever made (boot the configured path).
pub fn active_path(pointer: &Path) -> Result<Option<PathBuf>> {
    Ok(lines(pointer)?.pop().map(|f| PathBuf::from(&f[3])))
}

/// True when `path` was the live file before some earlier switch.
pub(super) fn was_live(pointer: &Path, path: &Path) -> Result<bool> {
    let p = path.display().to_string();
    Ok(lines(pointer)?.iter().any(|f| f[2] == p))
}

impl Switcher {
    /// Owner-only: make `plan.new` the file the host boots from. Refused unless the plan
    /// is verified, still matches the files (`live` path, new sha256) and no earlier
    /// switch is waiting for a reboot. Row, audit and pointer line succeed together or the
    /// transaction rolls back.
    pub fn switch(
        &self,
        proof: &OwnerStepUp,
        plan: &SwitchPlan,
        audit: &dyn SwitchAudit,
    ) -> Result<Switched> {
        let Some(verified) = &plan.verified else {
            let why = plan.refusal.clone().unwrap_or_default();
            return Err(Error::Unverified(why));
        };
        if line_path(&self.live)? != plan.live {
            return Err(Error::Switch("plan is for another live file".into()));
        }
        if file_sha(&plan.new)? != plan.new_sha256 {
            return Err(Error::Unverified("file changed since the plan".into()));
        }
        if let Some(a) = active_path(&self.pointer)?.filter(|a| *a != plan.live) {
            let msg = format!("switch to {} pending until reboot", a.display());
            return Err(Error::Switch(msg));
        }
        let id = Ulid::new().to_string().to_ascii_lowercase();
        let (actor, at) = (proof.user().to_string(), now_ms());
        let (old, new) = (
            plan.live.display().to_string(),
            plan.new.display().to_string(),
        );
        let line = format!("{at}\t{id}\t{old}\t{new}\t{}\n", plan.new_sha256);
        self.store.write(|c| {
            c.execute(
                "INSERT INTO backups_switches (id, at, actor, old_path, old_sha256, new_path,
                 new_sha256, verified) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    id,
                    at,
                    actor,
                    old,
                    plan.live_sha256,
                    new,
                    plan.new_sha256,
                    verified.label()
                ],
            )?;
            let change = SwitchChange {
                id: &id,
                actor: &actor,
                old_path: &old,
                new_path: &new,
                new_sha256: &plan.new_sha256,
            };
            audit.record(c, &change)?;
            append(&self.pointer, &line)
                .map_err(|e| lilith_store::Error::Refused(format!("pointer: {e}")))
        })?;
        Ok(Switched {
            id,
            old: plan.live.clone(),
            new: plan.new.clone(),
        })
    }
}

/// Append one line (append mode, never truncates) and sync it to disk.
fn append(pointer: &Path, line: &str) -> std::io::Result<()> {
    let mut f = OpenOptions::new().create(true).append(true).open(pointer)?;
    f.write_all(line.as_bytes())?;
    f.sync_all()
}
