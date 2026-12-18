//! Daily counts per step and variant, aggregates only (`funnels_daily`). A visitor who
//! sends GPC or DNT counts in the step's anonymous total (variant `''`), never by variant.

use std::collections::HashMap;

use crate::book::Book;
use crate::error::Result;
use crate::model::Step;

/// What happened on a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// A step page was served.
    View,
    /// A new sign-up on a capture step.
    Lead,
}

impl Event {
    fn as_str(self) -> &'static str {
        match self {
            Event::View => "view",
            Event::Lead => "lead",
        }
    }
}

/// Views and leads of one variant (`id` empty: the anonymous total).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally {
    pub id: String,
    pub label: String,
    pub views: i64,
    pub leads: i64,
}

/// One step's counts: the whole step and each variant (anonymous last, when any).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepStats {
    pub step: Step,
    pub views: i64,
    pub leads: i64,
    pub variants: Vec<Tally>,
}

/// Leads over views, 0 when nothing was viewed; four decimals.
pub fn rate(leads: i64, views: i64) -> f64 {
    if views <= 0 {
        return 0.0;
    }
    (leads as f64 / views as f64 * 10_000.0).round() / 10_000.0
}

/// The day number (days since the epoch, UTC) of `ms`.
pub fn day_of(ms: i64) -> i64 {
    ms.div_euclid(86_400_000)
}

impl Book {
    /// Add one `ev` to today's count for `step` (and `variant`, None = anonymous).
    pub fn count(&self, step: &str, variant: Option<&str>, ev: Event) -> Result<()> {
        let day = day_of((self.now)());
        self.store.write(|c| {
            c.execute(
                "INSERT INTO funnels_daily (day, step_id, variant_id, event, n) \
                 VALUES (?1, ?2, ?3, ?4, 1) ON CONFLICT (day, step_id, variant_id, event) \
                 DO UPDATE SET n = n + 1",
                (day, step, variant.unwrap_or(""), ev.as_str()),
            )
        })?;
        Ok(())
    }

    /// Every step of `funnel` with its counts over days `from..=to`.
    pub fn stats(&self, funnel: &str, from: i64, to: i64) -> Result<Vec<StepStats>> {
        let mut out = Vec::new();
        for step in self.steps(funnel)? {
            let q = "SELECT variant_id, event, SUM(n) FROM funnels_daily \
                     WHERE step_id = ?1 AND day BETWEEN ?2 AND ?3 GROUP BY variant_id, event";
            let rows = self
                .store
                .read(|c| c.all::<(String, String, i64)>(q, (&step.id, from, to)))?;
            let mut by: HashMap<String, (i64, i64)> = HashMap::new();
            for (v, ev, n) in rows {
                let e = by.entry(v).or_default();
                if ev == "lead" {
                    e.1 += n
                } else {
                    e.0 += n
                }
            }
            let mut variants: Vec<Tally> = self
                .variants(&step.id)?
                .into_iter()
                .map(|v| {
                    let (views, leads) = by.remove(&v.id).unwrap_or_default();
                    Tally {
                        id: v.id,
                        label: v.label,
                        views,
                        leads,
                    }
                })
                .collect();
            // Rows of deleted variants fold into the anonymous total.
            let (views, leads) = by.values().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            if views + leads > 0 {
                variants.push(Tally {
                    views,
                    leads,
                    ..Tally::default()
                });
            }
            let views = variants.iter().map(|t| t.views).sum();
            let leads = variants.iter().map(|t| t.leads).sum();
            out.push(StepStats {
                step,
                views,
                leads,
                variants,
            });
        }
        Ok(out)
    }
}
