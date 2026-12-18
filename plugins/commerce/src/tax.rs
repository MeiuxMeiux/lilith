//! Tax groups: a rate in basis points per (group, region), stored as revision rows
//! (the newest wins). A product names its group; the buyer's region picks the rate.
//! A missing (group, region) is a typed `Unknown`, never a silent zero.

use lilith_pricing::round::BPS_ONE;
use lilith_store::Conn;

use crate::error::{invalid, Result};
use crate::model::Commerce;
use crate::revs::{slugish, unknown};

impl Commerce {
    /// Set the rate for `group` in `region` (0..=10000 bps). Earlier rates stay as history.
    pub fn set_tax_rate(&self, group: &str, region: &str, rate_bps: u32) -> Result<()> {
        slugish(group, "tax group")?;
        slugish(region, "region")?;
        if rate_bps > BPS_ONE {
            return invalid(format!("tax rate {rate_bps} bps is over 100%"));
        }
        let now = self.now()?;
        self.store.write(|t| {
            t.execute(
                "INSERT INTO commerce_tax_rates (tax_group, region, rate_bps, set_ms)
                 VALUES (?1, ?2, ?3, ?4)",
                (group, region, rate_bps, now),
            )
        })?;
        Ok(())
    }

    /// The live rate for `group` in `region`.
    pub fn tax_rate(&self, group: &str, region: &str) -> Result<u32> {
        self.store
            .read(|t| rate_in(t, group, region))?
            .ok_or_else(|| unknown("tax group", format!("{group}@{region}")))
    }
}

pub(crate) fn rate_in(
    t: &Conn<'_>,
    group: &str,
    region: &str,
) -> lilith_store::Result<Option<u32>> {
    let row = t.opt::<(u32,)>(
        "SELECT rate_bps FROM commerce_tax_rates WHERE tax_group = ?1 AND region = ?2
         ORDER BY seq DESC LIMIT 1",
        (group, region),
    )?;
    Ok(row.map(|r| r.0))
}
