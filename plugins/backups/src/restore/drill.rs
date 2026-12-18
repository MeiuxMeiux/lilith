//! Restore drill: restore the newest `ok` run into a NEW directory under the drills
//! root (one per drill, left in place, never cleaned up by code), verify it, and insert
//! one `backups_drills` row (`drill_ok` / `drill_failed`). A failure raises one Alert.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use lilith_storage::ObjectStore;
use lilith_store::{params, Store, Ulid};

use super::{restore, verify};
use crate::{Alert, AlertSink, Error, Result};

/// Topic of the alert raised when a drill fails.
pub const DRILL_ALERT_TOPIC: &str = "backups.drill_failed";

/// What one drill did. `path` is the restored file when one was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrillOutcome {
    pub id: String,
    pub run_id: Option<String>,
    pub path: Option<PathBuf>,
    pub error: Option<String>,
}

impl DrillOutcome {
    /// True when the drill restored and verified the backup.
    pub fn ok(&self) -> bool {
        self.error.is_none()
    }
}

/// Drills one database's backups. `identity` comes from the vault (owner-entered).
pub struct Drill {
    store: Store,
    objects: Arc<dyn ObjectStore + Send + Sync>,
    root: PathBuf,
    identity: Arc<dyn age::Identity + Send + Sync>,
    alert: AlertSink,
}

impl std::fmt::Debug for Drill {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Drill")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

fn now_ms() -> i64 {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    i64::try_from(ms).unwrap_or(i64::MAX)
}

impl Drill {
    /// `root` is the drills directory (each drill gets a new `<root>/<drill id>/`).
    pub fn new(
        store: Store,
        objects: Arc<dyn ObjectStore + Send + Sync>,
        root: impl Into<PathBuf>,
        identity: Arc<dyn age::Identity + Send + Sync>,
        alert: AlertSink,
    ) -> Self {
        let root = root.into();
        Self {
            store,
            objects,
            root,
            identity,
            alert,
        }
    }

    /// Run one drill. Only bookkeeping failures (the drills row) return `Err`; a failed
    /// restore or check is a `drill_failed` outcome plus one [`Alert`].
    pub fn drill(&self) -> Result<DrillOutcome> {
        let id = Ulid::new().to_string().to_ascii_lowercase();
        let started = now_ms();
        let mut out = DrillOutcome {
            id: id.clone(),
            run_id: None,
            path: None,
            error: None,
        };
        if let Err(e) = self.attempt(&mut out) {
            out.error = Some(e.to_string());
        }
        let status = if out.ok() { "drill_ok" } else { "drill_failed" };
        let path = out.path.as_ref().map(|p| p.display().to_string());
        self.store.write(|c| {
            c.execute(
                "INSERT INTO backups_drills (id, run_id, started_at, finished_at, status,
                 path, error) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, out.run_id, started, now_ms(), status, path, out.error],
            )
        })?;
        if let Some(error) = &out.error {
            (self.alert)(&Alert {
                topic: DRILL_ALERT_TOPIC,
                run_id: id,
                error: error.clone(),
            });
        }
        Ok(out)
    }

    fn attempt(&self, out: &mut DrillOutcome) -> Result<()> {
        let latest: Option<(String, String)> = self.store.read(|c| {
            c.opt(
                "SELECT id, object_key FROM backups_runs WHERE status = 'ok'
                 ORDER BY started_at DESC, id DESC LIMIT 1",
                [],
            )
        })?;
        let (run_id, key) = latest.ok_or_else(|| Error::Restore("no ok backup run".into()))?;
        out.run_id = Some(run_id);
        let target = self.root.join(&out.id);
        let r = restore(&self.store, &*self.objects, &key, &*self.identity, &target)?;
        out.path = Some(r.path.clone());
        verify(&self.store, &r.run_id, &r.path)
    }
}

/// Age in ms of the newest backup that passed a drill (`None`: none verified yet).
pub fn last_verified_age_ms(store: &Store, now_ms: u64) -> Result<Option<u64>> {
    let row: Option<(i64,)> = store.read(|c| {
        c.opt(
            "SELECT r.started_at FROM backups_drills d JOIN backups_runs r ON r.id = d.run_id
             WHERE d.status = 'drill_ok' ORDER BY r.started_at DESC LIMIT 1",
            [],
        )
    })?;
    Ok(row.map(|(t,)| now_ms.saturating_sub(u64::try_from(t).unwrap_or(0))))
}
