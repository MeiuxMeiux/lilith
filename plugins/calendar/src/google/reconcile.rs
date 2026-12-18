//! Keep one remote event per live booked entry (the reconcile pattern):
//!   wanted  -> the event must exist with our times (insert, or update in place);
//!   not     -> the event must not exist (delete; already gone is fine).
//! The row is set `maybe` BEFORE a write, so a lost answer is cleaned up next pass;
//! the deterministic event id makes a retried insert land on the same event. A failure
//! keeps the row's error and is retried; it never touches the booking itself.

use std::collections::BTreeSet;

use super::api::Remote;
use super::{event_id, Keep, Wire};
use crate::error::Result;
use crate::provider::{Entry, Span};
use crate::store::Calendar;

/// What one reconcile pass did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reconciled {
    pub written: usize,
    pub removed: usize,
    pub failed: usize,
}

impl Calendar {
    /// Write (accept) one entry: `maybe` first, then `synced` or the error.
    pub fn google_write(&self, w: &dyn Wire, k: &dyn Keep, e: &Entry) -> Result<String> {
        let span = (e.span.start_ms, e.span.end_ms);
        let id = event_id(&e.uid);
        self.g_mark(&e.uid, span, "maybe", "")?;
        match self.g_put(w, k, e, &id) {
            Ok(()) => self.g_mark(&e.uid, span, "synced", "").map(|()| id),
            Err(err) => {
                self.g_mark(&e.uid, span, "maybe", &err.to_string())?;
                Err(err)
            }
        }
    }

    /// Remove (cancel) one entry's event; unknown uids are not an error.
    pub fn google_drop(&self, w: &dyn Wire, k: &dyn Keep, uid: &str) -> Result<()> {
        let Some((id, s, e, state)) = self.g_event(uid)? else {
            return Ok(());
        };
        if state == "deleted" {
            return Ok(());
        }
        match self.g_delete(w, k, &id) {
            Ok(()) => self.g_mark(uid, (s, e), "deleted", ""),
            Err(err) => {
                self.g_mark(uid, (s, e), &state, &err.to_string())?;
                Err(err)
            }
        }
    }

    /// Make the remote match `want` (the live accepted entries). Synced events are read
    /// back: missing, cancelled or moved by hand (drift) is written again.
    pub fn google_reconcile(
        &self,
        w: &dyn Wire,
        k: &dyn Keep,
        want: &[Entry],
    ) -> Result<Reconciled> {
        let mut r = Reconciled::default();
        let mut tally = |res: Result<()>, ok: &mut usize| match res {
            Ok(()) => *ok += 1,
            Err(_) => r.failed += 1,
        };
        let (mut written, mut removed) = (0, 0);
        for e in want {
            let row = self.g_event(&e.uid)?;
            let same = row.as_ref().is_some_and(|(id, s, en, st)| {
                st == "synced"
                    && (*s, *en) == (e.span.start_ms, e.span.end_ms)
                    && matches!(self.g_get(w, k, id), Ok(Remote::Live(sp)) if sp == e.span)
            });
            if !same {
                tally(self.google_write(w, k, e).map(drop), &mut written);
            }
        }
        let keep: BTreeSet<&str> = want.iter().map(|e| e.uid.as_str()).collect();
        for (uid, ..) in self.g_live()? {
            if !keep.contains(uid.as_str()) {
                tally(self.google_drop(w, k, &uid), &mut removed);
            }
        }
        r.written = written;
        r.removed = removed;
        Ok(r)
    }

    /// Spans of events we wrote (so freebusy does not count our own bookings twice).
    pub(crate) fn g_own(&self) -> Result<BTreeSet<Span>> {
        Ok(self
            .g_live()?
            .into_iter()
            .filter_map(|(_, s, e, _)| Span::new(s, e).ok())
            .collect())
    }
}
