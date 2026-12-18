//! BK-11 the intake tick (job `intake.tick`, run by the per-minute plugin ticker): expire
//! holds past their time, then turn each due notice (the nearest open reminder window
//! of the live setup's `remind_hours`, or "your hold ended") into one held mail in the
//! outbox. Held, like the accept confirmation: a human releases it; nothing is sent
//! here. Each notice is claimed once ([`Intake::mark_reminded`]) and the mail idem key
//! is checked first, so a repeat tick changes nothing. Mail off = holds still expire,
//! no notice is claimed (it is not lost to a mail outage inside its window).

use std::sync::Arc;

use lilith_plugin_intake::engine::preset::resolve_product;
use lilith_plugin_intake::engine::remind::{fill, template};
use lilith_plugin_intake::engine::zone::{local, zone};
use lilith_plugin_intake::request::Notice;
use lilith_plugin_intake::{Clock, Intake};
use lilith_store::Store;

use super::accept::{detail, mail, Accepts};
use crate::wire::Wiring;

/// The job kind (listed in [`crate::wire::RECURRING`]).
pub const JOB: &str = crate::wire::INTAKE_JOB;
/// Reminder windows when the setup names none.
const HOURS: [u32; 2] = [24, 2];

/// What one tick did: holds expired, notices mailed (held).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Ticked {
    pub expired: usize,
    pub mailed: usize,
}

/// The mail for `n`: the default template filled in the booking's venue time.
pub fn render(n: &Notice, what: &str) -> (String, String) {
    let r = &n.request;
    let tz = zone(&r.tz).or_else(|_| zone("UTC")).ok();
    let at = tz.and_then(|tz| local(r.start_ms, &tz).ok());
    let when = at.map_or_else(|| r.day.clone(), |t| t.strftime("%a %-d %b %Y").to_string());
    let clock = at.map_or_else(String::new, |t| t.strftime("%H:%M").to_string());
    let venue_time = format!("{clock} {}", r.tz).trim().to_string();
    let place = detail(r, "venue");
    let vars = [
        ("name", r.name.as_str()),
        ("what", what),
        ("when", when.as_str()),
        ("venue_time", venue_time.as_str()),
        ("place", place.as_str()),
    ];
    let m = fill(template(n.kind, None), &vars);
    (m.subject, m.body)
}

/// One tick on `clock`: expire, then hold one mail per due notice.
pub fn run(store: &Store, wiring: &Wiring, clock: Clock) -> Result<Ticked, String> {
    let (s, now) = (store.clone(), clock());
    let intake = Intake::with_clock(store.clone(), Arc::new(move || super::settings(&s)), clock);
    let e = |e: lilith_plugin_intake::IntakeError| e.to_string();
    let expired = intake.expire_holds().map_err(e)?;
    let mut out = Ticked { expired, mailed: 0 };
    if !mail::on(&Accepts::new(store, wiring)) {
        return Ok(out);
    }
    let live = intake.setup().ok().and_then(|p| resolve_product(&p).ok());
    let hours = live
        .as_ref()
        .and_then(|r| r.rules.remind_hours.clone())
        .unwrap_or_else(|| HOURS.to_vec());
    let what = live.map_or_else(|| "your booking".to_string(), |r| r.title.to_lowercase());
    for n in intake.reminders_due(&hours).map_err(e)? {
        if !intake.mark_reminded(&n).map_err(e)? {
            continue;
        }
        let key = format!("intake-{}-{}-{}", n.kind, n.request.id, n.hours);
        let why = "booking reminder: review, then release";
        let m = mail::hold(
            wiring,
            &n.request.email,
            render(&n, &what),
            (&key, why),
            now,
        )?;
        out.mailed += usize::from(m);
    }
    Ok(out)
}
