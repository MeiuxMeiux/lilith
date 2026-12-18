//! The runs view for the admin panel and the readiness check: every open upcoming run has
//! at least the minimum adults, each holding valid certs on the run day.

use serde::Serialize;

use crate::assign::fit;
use crate::config;
use crate::model::{Result, Seat};
use crate::roster::Roster;

/// `YYYY-MM-DD` (UTC) of `ms`.
pub fn day_of(ms: i64) -> String {
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunView {
    pub id: String,
    pub title: String,
    pub day: String,
    pub open: bool,
    pub min_adults: i64,
    /// Adults on the crew whose certs are valid on the run day.
    pub fit_adults: i64,
    pub cap: i64,
    pub booked: i64,
    pub crew: Vec<Seat>,
}

impl Roster {
    /// Upcoming runs (today on) with their crew, fit adults and crew cap.
    pub fn runs_view(&self) -> Result<Vec<RunView>> {
        let today = day_of((self.clock)());
        let runs = self.runs.upcoming(&today);
        Ok(self.store.read(|t| {
            let c = config::load(t)?;
            let mut out = Vec::with_capacity(runs.len());
            for r in runs {
                let (a, j) = fit(t, &r, &c.required)?;
                out.push(RunView {
                    crew: crate::assign::seats(t, &r.id)?,
                    cap: crate::ratio::cap(c.rule, a, j, r.seats),
                    min_adults: c.rule.min_adults,
                    fit_adults: a,
                    booked: r.booked,
                    open: r.open,
                    id: r.id,
                    title: r.title,
                    day: r.day,
                });
            }
            Ok(out)
        })?)
    }

    /// Readiness: green when every open upcoming run has its minimum of fit adults; red
    /// names the runs short. Any error is red (a guard never opens on doubt).
    pub fn ready(&self) -> std::result::Result<(), String> {
        let v = self
            .runs_view()
            .map_err(|e| format!("crew unreadable: {}", e.word()))?;
        let short: Vec<String> = v
            .iter()
            .filter(|r| r.open && r.fit_adults < r.min_adults)
            .map(|r| {
                format!(
                    "{} ({}): {} of {} adults",
                    r.title, r.day, r.fit_adults, r.min_adults
                )
            })
            .collect();
        if short.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "Runs short of certified adults: {}",
                short.join("; ")
            ))
        }
    }
}
