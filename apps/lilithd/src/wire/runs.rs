//! Runs wiring (DD-06, feature `runs`, off by default): the plugin over a store handle
//! walled to `runs_` and audited to the kernel chain, its host (session cookie, live RBAC,
//! guardianship) and its confirm gate. Guardianship: with feature `household` a member
//! books for the dependents their household owns, else for themself only. Gate: with
//! feature `waivers` every waiver document published by the run date must hold a valid
//! signature for the dependent at the run start; without it no gate is wired. Crew: with
//! feature `crew` the roster's cap limits each run (fail-closed: no fit adults, or crew
//! unreadable, means no seats); without it `NoCrew` (the run's own seats only).

use std::sync::Arc;

use lilith_auth::session::Sessions;
#[cfg(not(feature = "crew"))]
use lilith_plugin_runs::NoCrew;
use lilith_plugin_runs::{Crew, Requirement, Runs, RunsPlugin};
use lilith_sdk::Plugin;
use lilith_store::{AuditSink, PluginStore, Store};

use super::readiness::Readiness;

mod host;
mod switch;
use host::Live;
pub use switch::{follow, SWITCH};

/// Waiver documents published by `?2` (run start) that do not cover dependent `?1` then:
/// a signature signed by then, unexpired, unrevoked by then and, when the document
/// requires it, on the newest version published by then (the rules of
/// `Waivers::valid_for`). Read on the host store: the plugin wall forbids opening the
/// waivers handle inside the runs transaction.
#[cfg(feature = "waivers")]
const UNMET: &str = "SELECT COUNT(*) FROM waivers_docs d
    WHERE EXISTS (SELECT 1 FROM waivers_versions v WHERE v.doc = d.id AND v.published_ms <= ?2)
    AND NOT EXISTS (SELECT 1 FROM waivers_signatures s
      WHERE s.doc = d.id AND s.dependent_id = ?1 AND s.signed_ms <= ?2 AND s.expires_ms > ?2
      AND NOT EXISTS (SELECT 1 FROM waivers_revocations r WHERE r.signature = s.id AND r.at_ms <= ?2)
      AND (d.require_latest = 0 OR s.n = (SELECT MAX(v.n) FROM waivers_versions v
           WHERE v.doc = d.id AND v.published_ms <= ?2)))";

/// Every waiver document published by the run date covers the dependent at its start.
/// Any error (no waivers tables, a broken read) says no: the gate never opens on doubt.
#[cfg(feature = "waivers")]
#[allow(missing_debug_implementations)] // holds a store handle, never printed
struct Waived(Store);

#[cfg(feature = "waivers")]
impl Requirement for Waived {
    fn name(&self) -> &str {
        "waivers"
    }
    fn ok(&self, dependent: &str, at_ms: i64) -> bool {
        let q = |c: &lilith_store::Conn<'_>| c.one::<(i64,)>(UNMET, (dependent, at_ms));
        matches!(self.0.read(q), Ok((0,)))
    }
}

/// The confirm gate providers compiled into this build.
#[cfg(feature = "waivers")]
fn gates(store: &Store) -> Vec<Arc<dyn Requirement>> {
    vec![Arc::new(Waived(store.clone()))]
}

/// No gate providers compiled in.
#[cfg(not(feature = "waivers"))]
fn gates(_store: &Store) -> Vec<Arc<dyn Requirement>> {
    Vec::new()
}

/// The crew cap compiled into this build (a roster that cannot be opened caps at none).
#[cfg(feature = "crew")]
fn crew(store: &Store) -> Arc<dyn Crew> {
    crate::wire::crew::cap(store).unwrap_or_else(|| Arc::new(NoCap))
}

/// No crew plugin compiled in: the run's own seats only.
#[cfg(not(feature = "crew"))]
fn crew(_store: &Store) -> Arc<dyn Crew> {
    Arc::new(NoCrew)
}

/// Crew compiled in but its roster failed to open: every run caps at zero.
#[cfg(feature = "crew")]
struct NoCap;

#[cfg(feature = "crew")]
impl Crew for NoCap {
    fn cap(&self, _run: &str) -> Option<i64> {
        Some(0)
    }
}

/// The service over `store` (walled, audited) and the compiled gate providers.
pub fn service(store: &Store) -> Result<Runs, String> {
    let handle = PluginStore::new(store.clone(), "runs_").map_err(|e| e.to_string())?;
    let sink: AuditSink =
        Arc::new(|c, e| crate::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data));
    let runs = Runs::new(
        handle.with_audit(sink),
        gates(store),
        crew(store),
        Arc::new(crate::wire::now_ms),
    );
    #[cfg(feature = "intake")]
    let runs = runs.with_busy(super::one_bus::charter_on(store));
    Ok(runs)
}

/// The runs plugin, its routes wired (bare plugin on a wiring failure, so migrations still
/// run and `/ping` still answers).
pub fn plugin(store: &Store, sessions: &Sessions, rd: &Readiness) -> Arc<dyn Plugin> {
    let live = Live {
        sessions: sessions.clone(),
        store: store.clone(),
    };
    match service(store) {
        Ok(r) => Arc::new(RunsPlugin::new(
            switch::synced(store, rd, r),
            Arc::new(live),
        )),
        Err(e) => {
            tracing::error!(error = %e, "runs wiring failed; routes off");
            Arc::new(RunsPlugin::default())
        }
    }
}
