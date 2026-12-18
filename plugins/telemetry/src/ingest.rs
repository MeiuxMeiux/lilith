//! The telemetry handle over a store handle walled to `telemetry_` (SECURITY-REVIEW-1 P9): [`Telemetry::ingest`] folds a batch into
//! daily aggregates under this week's install hash, counting dropped events per reason;
//! [`Telemetry::forget`] removes one install's rows (scoped DELETE by hash only).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use lilith_store::PluginStore;

pub use crate::batch::{
    valid_install_id, Batch, Clock, Error, Incoming, Report, Result, MAX_BATCH,
};
use crate::salt;
use crate::schema::Schema;

const DAY_MS: i64 = 86_400_000;

/// The telemetry handle. Cheap to clone.
#[derive(Clone)]
pub struct Telemetry {
    store: PluginStore,
    schema: Arc<Schema>,
    clock: Clock,
}

impl fmt::Debug for Telemetry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Telemetry").finish_non_exhaustive()
    }
}

impl Telemetry {
    /// Telemetry over a migrated store, walled by the host to `telemetry_`.
    pub fn new(store: PluginStore, schema: Schema, clock: Clock) -> Self {
        Self {
            store,
            schema: Arc::new(schema),
            clock,
        }
    }

    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    /// Days since the epoch (UTC).
    pub fn today(&self) -> i64 {
        (self.clock)().div_euclid(DAY_MS)
    }

    /// Fold a batch into today's aggregates. A bad install id or an oversized batch
    /// refuses the whole batch; a bad event is dropped and counted by reason.
    pub fn ingest(&self, b: &Batch) -> Result<Report> {
        if !valid_install_id(&b.install_id) {
            return Err(Error::Bad("install_id"));
        }
        if b.events.len() > MAX_BATCH {
            return Err(Error::Bad("too many events"));
        }
        let today = self.today();
        let checked: Vec<_> = b
            .events
            .iter()
            .map(|e| (e, self.schema.check(&e.name, &e.props)))
            .collect();
        Ok(self.store.write(|c| {
            salt::blank_old(c, today)?;
            let s = salt::current(c, today)?.ok_or_else(|| lilith_store::Error::Refused("salt blanked".into()))?;
            let hash = salt::hash(&s, &b.install_id);
            let mut r = Report { accepted: 0, rejected: 0 };
            for (e, res) in checked {
                match res {
                    Ok(props) => {
                        c.execute(
                            "INSERT INTO telemetry_daily (day, install_hash, name, props_json, count) \
                             VALUES (?1, ?2, ?3, ?4, 1) ON CONFLICT (day, install_hash, name, props_json) \
                             DO UPDATE SET count = count + 1",
                            (today, &hash, &e.name, &props),
                        )?;
                        r.accepted += 1;
                    }
                    Err(why) => {
                        c.execute(
                            "INSERT INTO telemetry_rejected (day, reason, count) VALUES (?1, ?2, 1) \
                             ON CONFLICT (day, reason) DO UPDATE SET count = count + 1",
                            (today, why.as_str()),
                        )?;
                        r.rejected += 1;
                    }
                }
            }
            Ok(r)
        })?)
    }

    /// Deletion request: remove this install's rows under every live salt. Scoped
    /// `DELETE ... WHERE install_hash = ?` only. Returns the rows removed.
    pub fn forget(&self, install_id: &str) -> Result<usize> {
        if !valid_install_id(install_id) {
            return Err(Error::Bad("install_id"));
        }
        let today = self.today();
        Ok(self.store.write(|c| {
            salt::blank_old(c, today)?;
            let mut n = 0;
            for s in salt::live(c)? {
                n += c.execute(
                    "DELETE FROM telemetry_daily WHERE install_hash = ?1",
                    [salt::hash(&s, install_id)],
                )?;
            }
            Ok(n)
        })?)
    }

    /// Blank salts at least 8 days old (also runs on every ingest and forget).
    pub fn rotate(&self) -> Result<usize> {
        let today = self.today();
        Ok(self.store.write(|c| salt::blank_old(c, today))?)
    }

    /// Admin view (`telemetry.view`): `(name, props_json, total)` for one day, summed
    /// over installs (no hash leaves the store).
    pub fn totals(&self, day: i64) -> Result<Vec<(String, String, i64)>> {
        Ok(self.store.read(|c| {
            c.all(
                "SELECT name, props_json, SUM(count) FROM telemetry_daily WHERE day = ?1 \
                 GROUP BY name, props_json ORDER BY name, props_json",
                [day],
            )
        })?)
    }

    /// Dropped events for one day, per reason.
    pub fn rejected(&self, day: i64) -> Result<BTreeMap<String, i64>> {
        Ok(self
            .store
            .read(|c| {
                c.all::<(String, i64)>(
                    "SELECT reason, count FROM telemetry_rejected WHERE day = ?1",
                    [day],
                )
            })?
            .into_iter()
            .collect())
    }
}
