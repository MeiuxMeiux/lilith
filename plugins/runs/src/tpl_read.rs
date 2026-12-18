//! Staff calendar reads: runs by local day with seat counts and the price line, and the
//! template list (seats + list price from the settings). Edits: `tpl_edit.rs`.

use lilith_store::{FromRow, Row};
use serde::Serialize;

use crate::model::{Error, Result};
use crate::run::{Run, RUN_COLS};
use crate::sched::date;
use crate::{config, price, tx, Runs};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Promo {
    pub name: String,
    pub price: i64,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Price {
    pub list: i64,
    pub promo: Option<Promo>,
}

/// One run on the staff calendar. `seats` is the capacity in force; `held` live holds and
/// offers, `booked` pending-checks + confirmed seats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CalRun {
    pub id: String,
    pub title: String,
    pub template: Option<String>,
    pub starts: i64,
    pub ends: i64,
    pub tz: String,
    pub seats: i64,
    pub held: i64,
    pub booked: i64,
    pub open: bool,
    pub cancelled: bool,
    pub price: Price,
}

/// A template as the panel edits it (`start` is local `HH:MM`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TplRow {
    pub id: String,
    pub title: String,
    pub days: Vec<u8>,
    pub start: String,
    pub minutes: i64,
    pub from: String,
    pub to: String,
    pub skips: Vec<String>,
    pub tz: String,
    pub seats: i64,
    pub list: i64,
    pub on: bool,
}

const BOOKED: &str = "SELECT COUNT(*) FROM runs_seats WHERE run_id = ?1
                      AND state IN ('pending_checks','confirmed')";
const NAME: &str = "SELECT name FROM runs_templates WHERE id = ?1";
const TPL: &str = "SELECT id, name, weekdays, start_min, block_min, from_day, to_day, skip,
                   tz, active FROM runs_templates ORDER BY from_day, name, id";

fn split(s: &str) -> impl Iterator<Item = &str> {
    s.split(',').filter(|x| !x.is_empty())
}

/// `seats` and `list` are left 0 here; [`Runs::templates`] fills them from the settings.
impl FromRow for TplRow {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        let (days, start, skips): (String, i64, String) = (r.get(2)?, r.get(3)?, r.get(7)?);
        Ok(Self {
            id: r.get(0)?,
            title: r.get(1)?,
            days: split(&days).filter_map(|d| d.parse().ok()).collect(),
            start: format!("{:02}:{:02}", start / 60, start % 60),
            minutes: r.get(4)?,
            from: r.get(5)?,
            to: r.get(6)?,
            skips: split(&skips).map(String::from).collect(),
            tz: r.get(8)?,
            seats: 0,
            list: 0,
            on: r.get::<_, i64>(9)? != 0,
        })
    }
}

impl Runs {
    /// Runs whose local day is in `[from, to]` (`YYYY-MM-DD`), by start; at most 1000.
    pub fn calendar(&self, from: &str, to: &str) -> Result<Vec<CalRun>> {
        let (f, l) = (date(from)?, date(to)?);
        if l < f {
            return Err(Error::Invalid("to before from".into()));
        }
        let now = self.now();
        self.db.read(|t| {
            let c = config::load(t)?;
            let q = format!(
                "SELECT {RUN_COLS} FROM runs_items WHERE day >= ?1 AND day <= ?2
                 ORDER BY starts_ms, id LIMIT 1000"
            );
            let mut out = Vec::new();
            for r in t.all::<Run>(&q, (f.to_string(), l.to_string()))? {
                let (booked,) = t.one::<(i64,)>(BOOKED, [&r.id])?;
                let held = tx::taken(t, &r.id, now)? - booked;
                let title = match &r.template {
                    Some(id) => t.opt::<(String,)>(NAME, [id])?.map(|n| n.0),
                    None => None,
                };
                let list = r.list_cents.unwrap_or(c.list_cents);
                let promo = price::quote(t, &c, &r, ("", ""), None, now)
                    .ok()
                    .and_then(|q| {
                        q.promo.map(|name| Promo {
                            name,
                            price: q.price_cents,
                        })
                    });
                out.push(CalRun {
                    seats: tx::capacity(&c, self.crew.as_ref(), &r),
                    title: title.unwrap_or_else(|| "Run".into()),
                    template: r.template,
                    starts: r.starts_ms,
                    ends: r.ends_ms,
                    held: held.max(0),
                    booked,
                    open: r.open,
                    cancelled: r.cancelled,
                    price: Price { list, promo },
                    id: r.id,
                    tz: r.tz,
                });
            }
            Ok(Ok(out))
        })?
    }

    /// Every template, earliest first.
    pub fn templates(&self) -> Result<Vec<TplRow>> {
        self.db.read(|t| {
            let c = config::load(t)?;
            let mut rows = t.all::<TplRow>(TPL, ())?;
            for r in &mut rows {
                (r.seats, r.list) = (c.seats, c.list_cents);
            }
            Ok(Ok(rows))
        })?
    }
}
