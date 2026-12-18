//! The stored side: daily aggregate upserts, reads for the routes, retention and forget.
//! Rows are aggregates only; a forget or a retention sweep deletes whole old days.

use std::sync::Arc;

use lilith_store::{PluginStore, Result};
use serde_json::{json, Value};

use crate::classify::Hit;
use crate::day;

/// Default and bounds for `retention_days`.
pub const RETENTION: i64 = 400;
pub const RETENTION_MIN: i64 = 30;
pub const RETENTION_MAX: i64 = 3650;
/// Most rows a top list returns.
const TOP: i64 = 50;

/// Clock in ms since the epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// Counts over the walled `visits_` store.
#[derive(Clone)]
pub struct Tally {
    pub(crate) store: PluginStore,
    now: Clock,
}

impl std::fmt::Debug for Tally {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Tally")
    }
}

impl Tally {
    pub fn new(store: PluginStore, now: Clock) -> Self {
        Self { store, now }
    }

    /// Today (UTC day).
    pub fn today(&self) -> i64 {
        day::of((self.now)())
    }

    /// Add one hit on `day`. `uniques` is the day's in-memory distinct count (ignored
    /// for anonymous hits, which only move the anonymous total).
    pub fn record(&self, day: i64, hit: &Hit, uniques: usize) -> Result<()> {
        self.store.write(|c| {
            if hit.anon {
                c.execute(
                    "INSERT INTO visits_uniques (day, n, anon) VALUES (?1, 0, 1) \
                     ON CONFLICT (day) DO UPDATE SET anon = anon + 1",
                    [day],
                )?;
                return Ok(());
            }
            c.execute(
                "INSERT INTO visits_daily (day, path, ref_host, device, country, n) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 1) ON CONFLICT (day, path, ref_host, device, country) \
                 DO UPDATE SET n = n + 1",
                (day, &hit.path, &hit.ref_host, hit.device, &hit.country),
            )?;
            c.execute(
                "INSERT INTO visits_uniques (day, n, anon) VALUES (?1, ?2, 0) \
                 ON CONFLICT (day) DO UPDATE SET n = max(n, ?2)",
                (day, uniques as i64),
            )?;
            Ok(())
        })
    }

    /// Totals for days `from..=to`, and one row per day that has any.
    pub fn summary(&self, from: i64, to: i64) -> Result<Value> {
        self.store.read(|c| {
            let rows = c.all::<(i64, i64, i64, i64)>(
                "SELECT u.day, u.n, u.anon, COALESCE((SELECT SUM(d.n) FROM visits_daily d \
                 WHERE d.day = u.day), 0) FROM visits_uniques u \
                 WHERE u.day BETWEEN ?1 AND ?2 ORDER BY u.day",
                (from, to),
            )?;
            let (mut views, mut uniq, mut anon) = (0, 0, 0);
            let days: Vec<Value> = rows
                .into_iter()
                .map(|(d, u, a, v)| {
                    (views, uniq, anon) = (views + v, uniq + u, anon + a);
                    json!({"day": day::format(d), "n": v, "uniques": u, "anonymous": a})
                })
                .collect();
            Ok(
                json!({"from": day::format(from), "to": day::format(to), "total": views,
                "uniques": uniq, "anonymous": anon, "days": days}),
            )
        })
    }

    /// Top values of one column (`path`, `ref_host`, `device`, `country`) by views, as
    /// `{<name>: value, n}` rows (`ref_host` is named `host`), the panel's api.js contract.
    pub fn top(&self, col: &'static str, from: i64, to: i64) -> Result<Vec<Value>> {
        let name = match col {
            "path" | "device" | "country" => col,
            "ref_host" => "host",
            _ => return Ok(Vec::new()),
        };
        let sql = format!(
            "SELECT {col}, SUM(n) AS v FROM visits_daily WHERE day BETWEEN ?1 AND ?2 \
             GROUP BY {col} ORDER BY v DESC, {col} LIMIT {TOP}"
        );
        let rows = self
            .store
            .read(|c| c.all::<(String, i64)>(&sql, (from, to)))?;
        Ok(rows
            .into_iter()
            .map(|(k, v)| json!({ name: k, "n": v }))
            .collect())
    }
}
