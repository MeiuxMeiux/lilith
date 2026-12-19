//! HEARTH-09d: the tray's update and roll back steps around the release folders.
//! Which lilithd runs: `versions/<current>/lilithd` when `hearth.version` names a release
//! that holds one, else the lilithd beside the app. An update or a roll back stops
//! lilithd, snapshots or restores the database (rollback.rs), switches the pointer and
//! starts the lilithd it now names; every step's paths are appended to `logs/hearth.log`.
//! A failed step starts the lilithd that was running before, so the site comes back.

use std::io::{Error, ErrorKind, Result, Write};
use std::path::{Path, PathBuf};

use lilith_update::Version;

use super::rollback::{self, Rolled};
use super::versions::{self, State};

/// The tray's own log (beside lilithd.log). Lines are only ever appended.
pub const LOG: &str = "hearth.log";

/// The lilithd to run: the current release's, else the one in `beside` (the app's dir).
pub fn lilithd(root: &Path, beside: &Path) -> PathBuf {
    if let Ok(Some(s)) = versions::read(root) {
        let p = versions::exe(root, &s.current, "lilithd");
        if p.is_file() {
            return p;
        }
    }
    beside.join(format!("lilithd{}", std::env::consts::EXE_SUFFIX))
}

/// Updates are on only once a release key ships (keeper step K3; empty until then).
#[allow(clippy::const_is_empty)] // empty on purpose until K3
pub fn updates_on() -> bool {
    !crate::hermes::RELEASE_KEYS.is_empty()
}

/// An installed release newer than the current one (the highest), if any.
pub fn pending(root: &Path) -> Option<String> {
    let cur = versions::read(root).ok().flatten()?;
    let cur = Version::parse(&cur.current).ok()?;
    let rd = std::fs::read_dir(root.join("versions")).ok()?;
    rd.filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| Version::parse(&n).ok().map(|v| (v, n)))
        .filter(|(v, n)| *v > cur && versions::exe(root, n, "lilithd").is_file())
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, n)| n)
}

/// Appends one line to `logs/hearth.log` (created if missing, never truncated).
pub fn note(logs: &Path, line: &str) -> Result<()> {
    std::fs::create_dir_all(logs)?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs.join(LOG))?;
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    writeln!(f, "{secs} {line}")
}

/// Where the steps run: release root, the database, the logs dir and the app's dir.
pub struct Site<'a> {
    pub root: &'a Path,
    pub db: &'a Path,
    pub logs: &'a Path,
    pub beside: &'a Path,
}

impl Site<'_> {
    /// Stop, run `op`, then start whichever lilithd the pointer names afterwards (the old
    /// one when `op` failed before switching). `start` gets that lilithd's path.
    fn around<T>(
        &self,
        stop: impl FnOnce(),
        op: impl FnOnce() -> Result<T>,
        start: impl FnOnce(PathBuf),
    ) -> Result<T> {
        stop();
        let r = op();
        start(lilithd(self.root, self.beside));
        r
    }

    /// Switch to installed release `v`: snapshot the database into a NEW file first.
    pub fn update(
        &self,
        v: &str,
        stop: impl FnOnce(),
        start: impl FnOnce(PathBuf),
    ) -> Result<State> {
        if !versions::exe(self.root, v, "lilithd").is_file() {
            return Err(Error::new(
                ErrorKind::NotFound,
                format!("{v} not installed"),
            ));
        }
        let r = self.around(
            stop,
            || {
                if self.db.is_file() {
                    let snap = rollback::snapshot(self.root, self.db, v)?;
                    note(self.logs, &format!("snapshot {}", snap.display()))?;
                }
                versions::switch(self.root, v)
            },
            start,
        );
        let said = match &r {
            Ok(s) => format!("update to {} (from {:?})", s.current, s.previous),
            Err(e) => format!("update to {v} failed: {e}"),
        };
        note(self.logs, &said)?;
        r
    }

    /// Point back at the previous release; restored and kept paths go to the log.
    pub fn roll_back(&self, stop: impl FnOnce(), start: impl FnOnce(PathBuf)) -> Result<Rolled> {
        let r = self.around(stop, || rollback::rollback(self.root, self.db), start);
        let said = match &r {
            Ok(x) => format!(
                "roll back to {} (restored {:?}, kept {:?})",
                x.state.current, x.restored, x.kept
            ),
            Err(e) => format!("roll back failed: {e}"),
        };
        note(self.logs, &said)?;
        r
    }
}
