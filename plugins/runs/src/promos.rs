//! Admin price rules: named promos (on/off, dated, per-run or global) and coupons (code
//! hash only; `stacks` = may combine with the sibling discount).

use lilith_store::Ulid;

use crate::model::{Error, Result};
use crate::price::{code_hash, Promo};
use crate::Runs;

impl Runs {
    pub fn add_promo(&self, p: &Promo) -> Result<String> {
        if !["fixed", "off", "pct"].contains(&p.kind.as_str()) || p.value < 0 || p.name.is_empty() {
            return Err(Error::Invalid("bad promo".into()));
        }
        let id = Ulid::new().to_string();
        self.db.write(|t| {
            t.execute(
                "INSERT INTO runs_promos (id, name, kind, value, run_id, starts_ms, ends_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![
                    &id,
                    &p.name,
                    &p.kind,
                    p.value,
                    &p.run,
                    p.starts_ms,
                    p.ends_ms
                ],
            )
        })?;
        Ok(id)
    }

    /// Switch a promo on or off (the seeded launch promo is `seed-launch`).
    pub fn set_promo_active(&self, id: &str, on: bool) -> Result<()> {
        let q = "UPDATE runs_promos SET active = ?2 WHERE id = ?1";
        match self.db.write(|t| t.execute(q, (id, on as i64)))? {
            0 => Err(Error::Unknown),
            _ => Ok(()),
        }
    }

    /// A coupon (`off` cents | `pct`); `stacks` = may combine with the sibling discount.
    pub fn add_coupon(
        &self,
        code: &str,
        kind: &str,
        value: i64,
        max: Option<i64>,
        stacks: bool,
    ) -> Result<String> {
        if !["off", "pct"].contains(&kind) || value < 0 || code.trim().is_empty() || code.len() > 64
        {
            return Err(Error::Invalid("bad coupon".into()));
        }
        let id = Ulid::new().to_string();
        self.db.write(|t| {
            t.execute(
                "INSERT INTO runs_coupons (id, code_hash, kind, value, max_uses, stacks)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![&id, code_hash(code), kind, value, max, stacks as i64],
            )
        })?;
        Ok(id)
    }
}
