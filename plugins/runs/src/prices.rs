//! A1-08: the Prices view's reads and switches over promos, coupons and add-ons (each was
//! create-only). Coupon codes are stored hashed: the list never has one; the admin sees a
//! code once, in the create reply. Switching off stops a rule applying to new holds; held
//! seats keep the price frozen at hold.

use lilith_store::Conn;
use serde::{Deserialize, Serialize};

use crate::model::{Error, Result};
use crate::Runs;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromoRow {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub value: i64,
    pub run: Option<String>,
    pub starts_ms: i64,
    pub ends_ms: Option<i64>,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CouponRow {
    pub id: String,
    pub kind: String,
    pub value: i64,
    pub max_uses: Option<i64>,
    pub stacks: bool,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddonRow {
    pub id: String,
    pub name: String,
    pub mode: String,
    pub cents: i64,
    pub cap: Option<i64>,
    pub zones: Vec<(String, i64)>,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Prices {
    pub promos: Vec<PromoRow>,
    pub coupons: Vec<CouponRow>,
    pub addons: Vec<AddonRow>,
}

/// One table's rows as JSON objects (the store maps at most 4 columns to a tuple).
fn rows<T: serde::de::DeserializeOwned>(t: &Conn<'_>, q: &str) -> lilith_store::Result<Vec<T>> {
    let all = t.all::<(String,)>(q, [])?;
    Ok(all
        .iter()
        .filter_map(|r| serde_json::from_str(&r.0).ok())
        .collect())
}

fn read(t: &Conn<'_>) -> lilith_store::Result<Prices> {
    let promos = rows(t, "SELECT json_object('id', id, 'name', name, 'kind', kind, 'value', value,
        'run', run_id, 'starts_ms', starts_ms, 'ends_ms', ends_ms, 'active', json(IIF(active, 'true', 'false')))
        FROM runs_promos ORDER BY active DESC, name, id")?;
    let coupons = rows(
        t,
        "SELECT json_object('id', id, 'kind', kind, 'value', value, 'max_uses', max_uses,
        'stacks', json(IIF(stacks, 'true', 'false')), 'active', json(IIF(active, 'true', 'false')))
        FROM runs_coupons ORDER BY active DESC, id",
    )?;
    let addons = rows(t, "SELECT json_object('id', a.id, 'name', a.name, 'mode', a.mode, 'cents', a.cents,
        'cap', a.cap, 'active', json(IIF(a.active, 'true', 'false')), 'zones', json((SELECT json_group_array(
        json_array(z.zone, z.cents)) FROM (SELECT * FROM runs_addon_zones z WHERE z.addon_id = a.id
        ORDER BY z.zone) z))) FROM runs_addons a ORDER BY a.active DESC, a.name, a.id")?;
    Ok(Prices {
        promos,
        coupons,
        addons,
    })
}

/// The three tables a switch may touch (never a caller string in SQL).
const TABLES: [(&str, &str); 3] = [
    ("promos", "runs_promos"),
    ("coupons", "runs_coupons"),
    ("addons", "runs_addons"),
];

impl Runs {
    /// Every promo, coupon (no code) and add-on, active first.
    pub fn prices(&self) -> Result<Prices> {
        Ok(self.db.read(read)?)
    }

    /// Switch one `kind` (`promos` | `coupons` | `addons`) row on or off, audited as `by`.
    pub fn set_price_active(&self, kind: &str, id: &str, on: bool, by: &str) -> Result<()> {
        let Some((_, table)) = TABLES.iter().find(|k| k.0 == kind) else {
            return Err(Error::Unknown);
        };
        let q = format!("UPDATE {table} SET active = ?2 WHERE id = ?1");
        self.db.write_audited(|t| {
            if t.execute(&q, (id, on as i64))? == 0 {
                return Ok((Err(Error::Unknown), None));
            }
            let d = serde_json::json!({ "kind": kind, "on": on });
            let a = crate::reqcheck::audit(by, "runs.price.active", format!("runs_{kind}:{id}"), d);
            Ok((Ok(()), a))
        })?
    }
}
