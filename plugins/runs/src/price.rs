//! Price at hold: list (run override or setting) -> named promo (per-run beats global;
//! fixed sale price | amount off | percent off; on, started, not ended) -> sibling
//! discount and/or coupon. The two discounts stack only when the coupon says so (admin
//! rule); otherwise the larger one applies. Everything is frozen on the seat.

use lilith_store::Conn;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config::Cfg;
use crate::model::{Error, Result, LIVE};
use crate::run::Run;
use crate::Runs;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Quote {
    pub list_cents: i64,
    pub promo: Option<String>,
    /// After the promo, before discounts.
    pub price_cents: i64,
    pub discount_cents: i64,
    pub coupon_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Promo {
    pub name: String,
    /// `fixed` (sale price) | `off` (cents) | `pct`.
    pub kind: String,
    pub value: i64,
    pub run: Option<String>,
    #[serde(default)]
    pub starts_ms: i64,
    pub ends_ms: Option<i64>,
}

pub(crate) fn code_hash(code: &str) -> String {
    let c = code.trim().to_ascii_uppercase();
    let d = Sha256::digest(c.as_bytes());
    d.iter().map(|b| format!("{b:02x}")).collect()
}

fn apply(kind: &str, value: i64, list: i64) -> i64 {
    let p = match kind {
        "fixed" => value,
        "off" => list - value,
        _ => list - list * value.clamp(0, 100) / 100,
    };
    p.clamp(0, list)
}

/// The quote for `dependent` of `guardian` on `run` at `now`.
pub(crate) fn quote(
    t: &Conn<'_>,
    c: &Cfg,
    run: &Run,
    who: (&str, &str),
    code: Option<&str>,
    now: i64,
) -> Result<Quote> {
    let list = run.list_cents.unwrap_or(c.list_cents);
    let promo = t.opt::<(String, String, i64)>(
        "SELECT name, kind, value FROM runs_promos WHERE active = 1 AND starts_ms <= ?2
         AND (ends_ms IS NULL OR ends_ms > ?2) AND (run_id = ?1 OR run_id IS NULL)
         ORDER BY run_id IS NULL, starts_ms DESC, id LIMIT 1",
        (&run.id, now),
    )?;
    let price = promo.as_ref().map_or(list, |(_, k, v)| apply(k, *v, list));
    let q = format!(
        "SELECT COUNT(*) FROM runs_seats WHERE run_id = ?1 AND guardian = ?2
         AND dependent <> ?3 AND state IN {LIVE}"
    );
    let (others,) = t.one::<(i64,)>(&q, (&run.id, who.0, who.1))?;
    let sib = if c.sibling_on && others > 0 {
        price * c.sibling_pct / 100
    } else {
        0
    };
    let (mut disc, mut coupon_id) = (sib, None);
    if let Some(code) = code.filter(|s| !s.trim().is_empty()) {
        type C = (String, String, i64, String);
        let row = t.opt::<C>(
            "SELECT id, kind, value, COALESCE(max_uses, -1) || ':' || stacks FROM runs_coupons
             WHERE code_hash = ?1 AND active = 1",
            [code_hash(code)],
        )?;
        let (id, kind, value, rule) = row.ok_or(Error::Coupon)?;
        let (max, stacks) = rule.split_once(':').unwrap_or(("-1", "0"));
        let q = format!("SELECT COUNT(*) FROM runs_seats WHERE coupon_id = ?1 AND state IN {LIVE}");
        let (used,) = t.one::<(i64,)>(&q, [&id])?;
        if max != "-1" && used >= max.parse::<i64>().unwrap_or(0) {
            return Err(Error::Coupon);
        }
        let cd = if kind == "off" {
            value.min(price)
        } else {
            price * value.clamp(0, 100) / 100
        };
        disc = if stacks == "1" { sib + cd } else { sib.max(cd) };
        coupon_id = Some(id);
    }
    Ok(Quote {
        list_cents: list,
        promo: promo.map(|p| p.0),
        price_cents: price,
        discount_cents: disc.min(price),
        coupon_id,
    })
}

impl Runs {
    /// The price a guardian would pay now (no hold, nothing written).
    pub fn quote(
        &self,
        run: &str,
        guardian: &str,
        dependent: &str,
        code: Option<&str>,
    ) -> Result<Quote> {
        let now = self.now();
        self.db.read(|t| {
            let c = crate::config::load(t)?;
            Ok(crate::run::get(t, run)
                .and_then(|r| quote(t, &c, &r, (guardian, dependent), code, now)))
        })?
    }
}
