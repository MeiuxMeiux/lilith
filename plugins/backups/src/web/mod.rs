//! Backups over HTTP (BETA-E2E-02a), mounted by the host at `/p/backups` behind the
//! kernel gate (session, CSRF on non-GET, disabled = 404). Every route is owner-only
//! (role read live); every write also needs a passkey step-up in the last 5 minutes,
//! refused as 403 `{"error":"step_up"}` so the panel can prompt and retry once.
//!
//! - `GET /status`: the key's recipient + last four, the newest runs and drills.
//! - `POST /key` `{identity}`: seal and store the owner's age identity (vault).
//! - `POST /run`: one backup now (snapshot -> zstd -> age -> the backups bucket).
//! - `POST /target` `{folder}`: runs go to that local folder (`<folder>/lilith-backups`);
//!   `{folder: null}` goes back to the bucket. Old runs stay readable where they landed.
//! - `POST /drill`: restore the newest ok run into a NEW file and verify it; the
//!   answer prints that path. The live database is never written, moved or replaced.
//!
//! Each write lands one kernel audit event in its own transaction (key) or right after
//! (run, drill; their rows are the record either way).

mod gate;
mod ops;
mod routes;
mod status;
mod target;

use std::path::PathBuf;
use std::sync::Arc;

use axum::http::HeaderMap;
use axum::Router;
use lilith_auth::session::Session;
use lilith_sdk::{JobHandler, MigrationSrc, Panel, Plugin};
use lilith_storage::ObjectStore;
use lilith_store::{Conn, Store};

use crate::keys::Sealer;
use crate::{AlertSink, Backups};

/// Audit actions recorded by the routes.
pub const KEY_ACTION: &str = "backups.key";
pub const RUN_ACTION: &str = "backups.run";
pub const DRILL_ACTION: &str = "backups.drill";
pub const TARGET_ACTION: &str = "backups.target";

/// What the routes ask the host for.
pub trait Host: Send + Sync {
    /// The live session behind the request's cookie, if any.
    fn session(&self, head: &HeaderMap) -> Option<Session>;
    /// The vault's seal port for (`backups`, `age-identity`).
    fn sealer(&self) -> Arc<dyn Sealer>;
    /// Append one kernel audit event on `c` (inside the caller's transaction).
    fn audit(
        &self,
        c: &Conn<'_>,
        actor: &str,
        action: &str,
        target: &str,
        data: &str,
    ) -> lilith_store::Result<()>;
    fn now_ms(&self) -> i64;
}

/// Where backups read and write on the host.
#[derive(Clone)]
pub struct Paths {
    /// The live database file (snapshotted read-only, never written).
    pub db: PathBuf,
    /// The backups bucket.
    pub objects: Arc<dyn ObjectStore + Send + Sync>,
    /// Drills root: each drill restores into a new `<drills>/<id>/` directory.
    pub drills: PathBuf,
    /// Private local dir for the temporary plaintext snapshot.
    pub work: PathBuf,
    /// Failed runs and drills.
    pub alert: AlertSink,
}

impl std::fmt::Debug for Paths {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Paths")
            .field("db", &self.db)
            .field("drills", &self.drills)
            .finish_non_exhaustive()
    }
}

/// The plugin with its routes and the `li-admin-backups` panel.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds the host
pub struct BackupsWeb {
    pub(crate) store: Store,
    pub(crate) host: Arc<dyn Host>,
    pub(crate) paths: Paths,
}

impl BackupsWeb {
    pub fn new(store: Store, host: Arc<dyn Host>, paths: Paths) -> Self {
        Self { store, host, paths }
    }

    /// The store runs and drills use: the current target, routed per object.
    pub(crate) fn objects(&self) -> Arc<dyn ObjectStore + Send + Sync> {
        let bucket = self.paths.objects.clone();
        Arc::new(crate::target::Routed::new(self.store.clone(), bucket))
    }
}

impl Plugin for BackupsWeb {
    fn manifest(&self) -> &'static str {
        Backups::default().manifest()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        Backups::default().migrations()
    }
    /// Declared (the queue knows the kinds); scheduled runs are a later card.
    fn jobs(&self) -> Vec<JobHandler> {
        Backups::default().jobs()
    }
    fn routes(&self) -> Option<Router> {
        Some(routes::router(self.clone()))
    }
    fn panels(&self) -> Vec<Panel> {
        vec![Panel {
            id: "backups".into(),
            title: "Backups".into(),
        }]
    }
}
