//! Crew wiring (DD-10, feature `crew`, off by default; implies `runs`): the roster over a
//! store handle walled to `crew_`, its host (session cookie, live RBAC), the runs it reads
//! from the runs plugin's tables on the host store, the cap adapter the runs plugin takes
//! in place of `NoCrew` ([`cap`]), and the readiness check `crew.adults`.

use std::sync::Arc;

use axum::http::{header, HeaderMap};
use lilith_auth::session::{from_cookie_header, Sessions};
use lilith_plugin_crew::{CrewPlugin, Host, Roster, RunRef, Runs};
use lilith_sdk::Plugin;
use lilith_store::{PluginStore, Store, Ulid};

use crate::wire::readiness::Readiness;

#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds service handles, never printed
struct Live {
    sessions: Sessions,
    store: Store,
}

impl Host for Live {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        let token = head
            .get_all(header::COOKIE)
            .iter()
            .find_map(|v| v.to_str().ok().and_then(from_cookie_header))?;
        let s = self.sessions.resolve(&self.store, token).ok()?;
        Some(s.user.to_string())
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        let Ok(user) = member.parse::<Ulid>() else {
            return false;
        };
        self.store
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }
}

/// A run's id, title, day and "open,seats,booked" (seats: the run's own, else the runs
/// default; booked: live seats). Four columns: the store's row tuples stop at four.
const RUNS: &str = "SELECT i.id, COALESCE(t.name, 'Run') || ' ' || i.day, i.day,
    (i.open = 1 AND i.cancelled = 0) || ',' ||
    COALESCE(i.seats, (SELECT CAST(value AS INTEGER) FROM runs_config WHERE key = 'seats'), '') || ',' ||
    (SELECT COUNT(*) FROM runs_seats s WHERE s.run_id = i.id AND (s.state IN
      ('pending_checks','confirmed') OR (s.state = 'held' AND s.hold_until > ?2)))
  FROM runs_items i LEFT JOIN runs_templates t ON t.id = i.template_id";

type Row = (String, String, String, String);

fn to_ref((id, title, day, n): Row) -> Option<RunRef> {
    let mut it = n.split(',');
    let open = it.next()? == "1";
    let seats = it.next()?.parse().ok();
    let booked = it.next()?.parse().ok()?;
    Some(RunRef {
        id,
        title,
        day,
        open,
        seats,
        booked,
    })
}

/// The runs plugin's tables, read on the host store. Any error = no run (never assign blind).
#[allow(missing_debug_implementations)] // holds a store handle, never printed
struct HostRuns(Store);

impl Runs for HostRuns {
    fn run(&self, id: &str) -> Option<RunRef> {
        let q = format!("{RUNS} WHERE i.id = ?1");
        let rows = self
            .0
            .read(|c| c.all::<Row>(&q, (id, crate::wire::now_ms())));
        rows.ok()?.into_iter().next().and_then(to_ref)
    }
    fn upcoming(&self, day: &str) -> Vec<RunRef> {
        let q = format!("{RUNS} WHERE i.day >= ?1 ORDER BY i.day, i.starts_ms");
        let rows = self
            .0
            .read(|c| c.all::<Row>(&q, (day, crate::wire::now_ms())));
        rows.map(|v| v.into_iter().filter_map(to_ref).collect())
            .unwrap_or_default()
    }
}

/// The crew cap the runs plugin reads (it may only lower capacity), read on the host
/// store: runs asks inside its own walled transaction, where a crew wall is refused.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct Cap(pub Roster, pub Store);

impl lilith_plugin_runs::Crew for Cap {
    fn cap(&self, run: &str) -> Option<i64> {
        self.1
            .read(|c| Ok(self.0.cap_in(c, run)))
            .unwrap_or(Some(0))
    }
}

/// The roster over `store`, walled to `crew_`.
pub fn roster(store: &Store) -> Result<Roster, String> {
    let handle = PluginStore::new(store.clone(), "crew_").map_err(|e| e.to_string())?;
    let runs: Arc<dyn Runs> = Arc::new(HostRuns(store.clone()));
    Ok(Roster::new(handle, runs, Arc::new(crate::wire::now_ms)))
}

/// The cap adapter for the runs wiring (`Arc::new(NoCrew)` becomes this).
pub fn cap(store: &Store) -> Option<Arc<dyn lilith_plugin_runs::Crew>> {
    roster(store)
        .ok()
        .map(|r| Arc::new(Cap(r, store.clone())) as Arc<dyn lilith_plugin_runs::Crew>)
}

/// Readiness: every open upcoming run has its minimum of certified adults.
pub fn register(rd: &Readiness, r: Roster) {
    rd.check(
        "crew.adults",
        "Every open run has its certified adults",
        "#/crew",
        move |_| r.ready(),
    );
}

/// The crew plugin, routes wired and its readiness check registered (bare plugin on a
/// wiring failure, so migrations still run and `/ping` still answers).
pub fn plugin(store: &Store, sessions: &Sessions, rd: &Readiness) -> Arc<dyn Plugin> {
    let live = Live {
        sessions: sessions.clone(),
        store: store.clone(),
    };
    match roster(store) {
        Ok(r) => {
            register(rd, r.clone());
            Arc::new(CrewPlugin::new(r, Arc::new(live)))
        }
        Err(e) => {
            tracing::error!(error = %e, "crew wiring failed; routes off");
            Arc::new(CrewPlugin::default())
        }
    }
}
