//! One backup attempt: record a `running` row, snapshot -> seal -> upload, then mark the
//! row `ok` (only after the upload succeeded) or `failed` plus an alert. Rows are never
//! deleted; a retry is a new row. The error is returned so the K1-04 queue backs off.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use lilith_storage::{sha256_hex, ObjectKey, ObjectStore};
use lilith_store::{params, Store, Ulid};

use crate::{seal, snapshot, Config, Error, Result};

/// Topic of the alert raised when a run fails.
pub const ALERT_TOPIC: &str = "backups.failed";

/// A failed run, handed to the host's alert sink (event bus, mail, panel badge).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub topic: &'static str,
    pub run_id: String,
    pub error: String,
}

/// Where alerts go. The host wires this to its event bus.
pub type AlertSink = Arc<dyn Fn(&Alert) + Send + Sync>;

/// A finished, uploaded backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub id: String,
    pub object_key: String,
    pub size: u64,
    pub sha256: String,
}

/// Runs backups of one database into one bucket (the `<product>-backups` store).
pub struct Runner {
    store: Store,
    objects: Arc<dyn ObjectStore + Send + Sync>,
    cfg: Config,
    alert: AlertSink,
}

impl std::fmt::Debug for Runner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Runner")
            .field("cfg", &self.cfg)
            .finish_non_exhaustive()
    }
}

fn now_ms() -> i64 {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    i64::try_from(ms).unwrap_or(i64::MAX)
}

impl Runner {
    /// `store` is the live database (with the backups migration applied); `objects`
    /// is the backups bucket; `alert` receives one [`Alert`] per failed run.
    pub fn new(
        store: Store,
        objects: Arc<dyn ObjectStore + Send + Sync>,
        cfg: Config,
        alert: AlertSink,
    ) -> Self {
        Self {
            store,
            objects,
            cfg,
            alert,
        }
    }

    /// Run one backup. `reason` is recorded on the row (e.g. "schedule", "manual").
    pub fn run(&self, reason: &str) -> Result<Run> {
        let id = Ulid::new().to_string();
        let reason: String = reason.chars().take(200).collect();
        self.store.write(|c| {
            c.execute(
                "INSERT INTO backups_runs (id, reason, started_at) VALUES (?1, ?2, ?3)",
                params![id, reason, now_ms()],
            )
        })?;
        match self.attempt(&id) {
            Ok(run) => {
                let size = i64::try_from(run.size).unwrap_or(i64::MAX);
                self.store.write(|c| {
                    c.execute(
                        "UPDATE backups_runs SET status = 'ok', finished_at = ?2, size = ?3,
                         sha256 = ?4, object_key = ?5 WHERE id = ?1 AND status = 'running'",
                        params![id, now_ms(), size, run.sha256, run.object_key],
                    )
                })?;
                Ok(run)
            }
            Err(e) => {
                let error = e.to_string();
                // Best effort: the alert and the returned error still fire if this fails.
                let _ = self.store.write(|c| {
                    c.execute(
                        "UPDATE backups_runs SET status = 'failed', finished_at = ?2,
                         error = ?3 WHERE id = ?1 AND status = 'running'",
                        params![id, now_ms(), error],
                    )
                });
                (self.alert)(&Alert {
                    topic: ALERT_TOPIC,
                    run_id: id,
                    error,
                });
                Err(e)
            }
        }
    }

    fn attempt(&self, id: &str) -> Result<Run> {
        let mut tmp = tempfile::Builder::new();
        tmp.prefix("lilith-backup-");
        let dir = match &self.cfg.work_dir {
            Some(w) => tmp.tempdir_in(w)?,
            None => tmp.tempdir()?,
        };
        let snap = snapshot::take(&self.cfg.db, dir.path())?;
        // No counts, no upload: a run without recorded counts fails (O5-09 drills).
        crate::restore::record_counts(&self.store, id, &snap)?;
        let sealed = seal::seal(&snap, &self.cfg.recipient)?;
        let sha256 = sha256_hex(&sealed);
        let key = ObjectKey::parse(&format!("db/{}.zst.age", id.to_ascii_lowercase()))?;
        self.objects.put(&key, &sealed)?;
        let size = u64::try_from(sealed.len()).map_err(|_| Error::Config("backup too large"))?;
        Ok(Run {
            id: id.into(),
            object_key: key.as_str().into(),
            size,
            sha256,
        })
    }
}
