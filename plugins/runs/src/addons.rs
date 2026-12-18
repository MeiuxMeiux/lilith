//! Add-ons on a seat: flat cents or per-zone cents, each with an optional per-run cap
//! counted over live seats in the hold transaction. Prices are frozen on the seat.

use lilith_store::{Conn, Ulid};
use serde::Deserialize;

use crate::model::{Error, Result, LIVE};
use crate::Runs;

#[derive(Debug, Clone, Deserialize)]
pub struct Pick {
    pub addon: String,
    pub zone: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Addon {
    pub name: String,
    /// `flat` | `zone`.
    pub mode: String,
    #[serde(default)]
    pub cents: i64,
    pub cap: Option<i64>,
    /// (zone, cents) for `zone` mode.
    #[serde(default)]
    pub zones: Vec<(String, i64)>,
}

/// Price each pick (after expired holds were swept); refuses an unknown add-on or zone
/// and a full one.
pub(crate) fn price(
    t: &Conn<'_>,
    run: &str,
    picks: &[Pick],
) -> Result<Vec<(String, Option<String>, i64)>> {
    let mut out: Vec<(String, Option<String>, i64)> = Vec::new();
    for p in picks {
        if out.iter().any(|o| o.0 == p.addon) {
            return Err(Error::Invalid("add-on picked twice".into()));
        }
        let q =
            "SELECT mode, cents, COALESCE(cap, -1) FROM runs_addons WHERE id = ?1 AND active = 1";
        let (mode, flat, cap) = t
            .opt::<(String, i64, i64)>(q, [&p.addon])?
            .ok_or(Error::Unknown)?;
        let (zone, cents) = if mode == "zone" {
            let z = p.zone.clone().ok_or(Error::Invalid("zone needed".into()))?;
            let q = "SELECT cents FROM runs_addon_zones WHERE addon_id = ?1 AND zone = ?2";
            let (c,) = t.opt::<(i64,)>(q, (&p.addon, &z))?.ok_or(Error::Unknown)?;
            (Some(z), c)
        } else {
            (None, flat)
        };
        if cap >= 0 {
            let q = format!(
                "SELECT COUNT(*) FROM runs_seat_addons a JOIN runs_seats s ON s.id = a.seat_id
                 WHERE s.run_id = ?1 AND a.addon_id = ?2 AND s.state IN {LIVE}"
            );
            let (used,) = t.one::<(i64,)>(&q, (run, &p.addon))?;
            if used >= cap {
                return Err(Error::AddonFull);
            }
        }
        out.push((p.addon.clone(), zone, cents));
    }
    Ok(out)
}

impl Runs {
    pub fn add_addon(&self, a: &Addon) -> Result<String> {
        let ok_mode = a.mode == "flat" || (a.mode == "zone" && !a.zones.is_empty());
        if !ok_mode || a.cents < 0 || a.zones.iter().any(|z| z.1 < 0) || a.name.is_empty() {
            return Err(Error::Invalid("bad add-on".into()));
        }
        let id = Ulid::new().to_string();
        self.db.write(|t| {
            t.execute(
                "INSERT INTO runs_addons (id, name, mode, cents, cap) VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![&id, &a.name, &a.mode, a.cents, a.cap],
            )?;
            for (z, c) in &a.zones {
                t.execute(
                    "INSERT INTO runs_addon_zones (addon_id, zone, cents) VALUES (?1, ?2, ?3)",
                    (&id, z, c),
                )?;
            }
            Ok(())
        })?;
        Ok(id)
    }
}
