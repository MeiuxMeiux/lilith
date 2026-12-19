//! Backups (card O5-08): online SQLite snapshot (backup API, temp file, live db
//! untouched) -> zstd -> age to the owner's public recipient -> the backups bucket
//! through `lilith-storage`. Each attempt is a `backups_runs` row, never deleted;
//! retention is the bucket lifecycle (S5-06), never deletes in code.
//!
//! Scheduling is the K1-04 job kind [`JOB_KIND`]: the host enqueues it with
//! [`schedule_key`] as the idempotency key (one per day) and [`MAX_ATTEMPTS`]; a failed
//! run marks its row `failed`, raises an [`Alert`] and returns the error, so the queue
//! retries with backoff. Step-up gating lives in the routes ([`web`]).
//!
//! Restore (O5-09, [`restore()`]) always writes a NEW file in a new directory; the
//! nightly [`DRILL_JOB_KIND`] job (same [`schedule_key`], [`DRILL_MAX_ATTEMPTS`]) runs a
//! [`Drill`] and records `drill_ok` / `drill_failed`.
//!
//! Switching the live database to a restored file (O5-09b, [`Switcher`]) is owner-only
//! with a fresh step-up; it appends to a pointer the host reads at next boot and never
//! touches the old file.
//!
//! Over HTTP (BETA-E2E-02a, [`web::BackupsWeb`]): owner-only routes with step-up on every
//! write, the owner's age identity vault-sealed in `backups_keys` ([`keys`]).
//! Targets (HEARTH-08, [`target`]): the bucket or an owner-picked local folder.
//! [`last_good_age_ms`] (W8-02) feeds Heimdall's "no good backup in N hours" alarm.

mod config;
mod error;
pub mod keys;
mod restore;
mod run;
mod seal;
mod snapshot;
mod stale;
mod switch;
pub mod target;
pub mod web;

use std::sync::Arc;

use lilith_sdk::{JobHandler, MigrationSrc, Plugin};

pub use config::Config;
pub use error::{Error, Result};
pub use restore::{
    last_verified_age_ms, restore, verify, Drill, DrillOutcome, Restored, DRILL_ALERT_TOPIC,
    RESTORED_FILE,
};
pub use run::{Alert, AlertSink, Run, Runner, ALERT_TOPIC};
pub use seal::open;
pub use stale::last_good_age_ms;
pub use switch::{
    active_path, OwnerStepUp, SwitchAudit, SwitchChange, SwitchPlan, Switched, Switcher, Verified,
    SWITCH_ACTION,
};

/// The K1-04 job kind that runs one backup.
pub const JOB_KIND: &str = "backups.run";
/// The K1-04 job kind that runs one restore drill (nightly).
pub const DRILL_JOB_KIND: &str = "backups.drill";
/// A failed drill is a finding, not a transient: alert once, no retries.
pub const DRILL_MAX_ATTEMPTS: u32 = 1;
/// Attempts before the job is `dead` (each failure backs off exponentially).
pub const MAX_ATTEMPTS: u32 = 6;
/// The v1 migration, for hosts and tests that apply it directly.
pub const MIGRATION_V1: &str = include_str!("../migrations/0001_init.sql");
/// The v2 migration (run row counts, drills).
pub const MIGRATION_V2: &str = include_str!("../migrations/0002_drills.sql");
/// The v3 migration (append-only live-file switches).
pub const MIGRATION_V3: &str = include_str!("../migrations/0003_switches.sql");
/// The v4 migration (the owner's vault-sealed age identity).
pub const MIGRATION_V4: &str = include_str!("../migrations/0004_keys.sql");
/// The v5 migration (backup targets: bucket or a local folder, HEARTH-08).
pub const MIGRATION_V5: &str = include_str!("../migrations/0005_targets.sql");

/// Idempotency key for the daily backup: one job per UTC day.
pub fn schedule_key(now_ms: u64) -> String {
    format!("day-{}", now_ms / 86_400_000)
}

/// The plugin. Without a [`Runner`] / [`Drill`] its jobs are declared but refuse to run.
#[derive(Debug, Default, Clone)]
pub struct Backups {
    runner: Option<Arc<Runner>>,
    drill: Option<Arc<Drill>>,
}

impl Backups {
    /// A plugin whose `backups.run` job uses `runner`.
    pub fn new(runner: Arc<Runner>) -> Self {
        Self {
            runner: Some(runner),
            drill: None,
        }
    }

    /// Also run `backups.drill` with `drill`.
    #[must_use]
    pub fn with_drill(mut self, drill: Arc<Drill>) -> Self {
        self.drill = Some(drill);
        self
    }
}

impl Plugin for Backups {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![
            MigrationSrc {
                version: 1,
                sql: MIGRATION_V1,
            },
            MigrationSrc {
                version: 2,
                sql: MIGRATION_V2,
            },
            MigrationSrc {
                version: 3,
                sql: MIGRATION_V3,
            },
            MigrationSrc {
                version: 4,
                sql: MIGRATION_V4,
            },
            MigrationSrc {
                version: 5,
                sql: MIGRATION_V5,
            },
        ]
    }
    fn jobs(&self) -> Vec<JobHandler> {
        let runner = self.runner.clone();
        let drill = self.drill.clone();
        vec![
            JobHandler::new(JOB_KIND, move |payload| match &runner {
                None => Err("backups: no runner configured".into()),
                Some(r) => r.run(payload).map(|_| ()).map_err(|e| e.to_string()),
            }),
            JobHandler::new(DRILL_JOB_KIND, move |_| match &drill {
                None => Err("backups: no drill configured".into()),
                Some(d) => match d.drill() {
                    Ok(o) => o.error.map_or(Ok(()), Err),
                    Err(e) => Err(e.to_string()),
                },
            }),
        ]
    }
}
