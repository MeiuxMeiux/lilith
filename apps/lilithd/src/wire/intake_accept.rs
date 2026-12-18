//! OH-30 accept relay: intake's request log is the outbox ([`Intake::request_feed`]).
//! After each intake write this walks the rows past its cursor: an `accept` whose
//! request is still accepted upserts one calendar entry (uid `intake-request-<id>`,
//! served by the ICS feed) and queues one held confirmation in mail (a human releases
//! it; nothing is sent from here); a move out of `accepted` cancels the entry.
//! Idempotent: an identical confirmed entry is left alone (no SEQUENCE bump) and the
//! mail idem key is checked first, so a replay from cursor 0 changes nothing. Calendar
//! or mail off (or compiled out) = that half skipped; the request is never affected.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use lilith_plugin_intake::request::Request;
use lilith_plugin_intake::Intake;
use lilith_store::Store;

use crate::wire::Wiring;

/// Log rows looked at per pass.
const BATCH: i64 = 100;
/// Log actions written by a correction or its undo (BK-06).
const CHANGES: [&str; 3] = ["reschedule", "edit", "undo"];

/// What one relay pass changed: calendar entries confirmed or cancelled, mails held.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Relayed {
    pub entries: usize,
    pub mails: usize,
}

/// The relay: intake reads, the host store, mail's wiring and a cursor.
#[allow(missing_debug_implementations)] // holds service handles
pub struct Accepts {
    intake: Intake,
    store: Store,
    wiring: Wiring,
    cursor: AtomicI64,
}

/// The calendar uid for request `id`.
pub fn uid(id: &str) -> String {
    format!("intake-request-{id}")
}

impl Accepts {
    pub fn new(store: &Store, wiring: &Wiring) -> Self {
        let intake = Intake::new(store.clone(), Arc::new(|| None));
        Self {
            intake,
            store: store.clone(),
            wiring: wiring.clone(),
            cursor: AtomicI64::new(0),
        }
    }

    /// Plugin `id` is enabled right now.
    pub fn on(&self, id: &str) -> bool {
        let w = self.wiring.get().map(|(p, _)| p.is_enabled(id));
        matches!(w, Ok(Ok(true)))
    }

    /// Consume every log row after the cursor. Errors are logged by the caller.
    pub fn relay(&self, now_ms: i64) -> Result<Relayed, String> {
        let mut out = Relayed::default();
        #[cfg(feature = "calendar")]
        let cal = self.on(crate::wire::calendar::ID);
        #[cfg(not(feature = "calendar"))]
        let cal = false;
        let mail = mail::on(self);
        loop {
            let after = self.cursor.load(Ordering::SeqCst);
            let rows = self.intake.request_feed(after, BATCH);
            let rows = rows.map_err(|e| e.to_string())?;
            let Some(last) = rows.last().map(|r| r.seq) else {
                return Ok(out);
            };
            for ev in &rows {
                let accept = ev.action == "accept";
                // BK-12: a correction supersedes a row in one tx; the successor carries
                // the entry (same uid, SEQUENCE+1), so the superseded row's cancel is skipped.
                let fix = CHANGES.contains(&ev.action.as_str());
                let carry = fix && ev.to == "accepted";
                let from_acc = ev.from.as_deref() == Some("accepted");
                if (fix && ev.to == "cancelled") || !(accept || carry || from_acc) {
                    continue;
                }
                let req = self.intake.get_request(&ev.request_id);
                let req = req.map_err(|e| e.to_string())?;
                let live = req.status == "accepted";
                if cal && (live || !accept) {
                    out.entries += usize::from(cal::entry(self, &req, live)?);
                }
                if mail && accept && live {
                    let key = format!("intake-accept-{}-{}", req.id, ev.seq);
                    let m = mail::confirm(&self.wiring, &req, &key, now_ms)?;
                    out.mails += usize::from(m);
                }
            }
            self.cursor.fetch_max(last, Ordering::SeqCst);
        }
    }
}

/// One short detail string from the request ("" when absent).
pub fn detail(r: &Request, key: &str) -> String {
    r.details
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

#[path = "intake_accept_cal.rs"]
mod cal;
#[path = "intake_accept_layer.rs"]
mod layer;
#[path = "intake_accept_mail.rs"]
pub mod mail;

pub use layer::wrap;
