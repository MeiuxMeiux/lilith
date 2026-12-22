//! The one gate every write that takes or asks for time goes through (submit, hold,
//! accept, correct, undo): the overlap with live requests, booked slots and whatever else
//! runs on the same resource ([`Shared`]), then the shortest booking. The owner overrides
//! each on its own ([`Allow`]), so saying yes to one never hides the other.

use std::sync::Arc;

use lilith_store::Conn;

use super::{rules::ReqRules, tx};
use crate::error::{IntakeError, Result};
use crate::intake::Intake;

/// Another booker of the same resource (scheduled runs on the one bus): is it in use in
/// `[start, end)` ms? Asked on the caller's own write connection, so no race; an error
/// aborts the write.
pub type Shared = Arc<dyn Fn(&Conn<'_>, i64, i64) -> lilith_store::Result<bool> + Send + Sync>;

/// What the owner already said yes to: one question each.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Allow {
    /// "Two bookings this day, I know".
    pub overlap: bool,
    /// "Shorter than my minimum, I know".
    pub short: bool,
}

impl ReqRules {
    /// `TooShort` under `requests.min_hours` (real elapsed time; 0 = no minimum).
    pub fn long_enough(&self, start_ms: i64, end_ms: i64) -> Result<()> {
        match end_ms.saturating_sub(start_ms) < self.min_ms {
            true => Err(IntakeError::TooShort {
                min_ms: self.min_ms,
            }),
            false => Ok(()),
        }
    }
}

impl Intake {
    /// Refuse times the other booker of the same resource already uses.
    pub fn with_shared(mut self, shared: Shared) -> Self {
        self.shared = Some(shared);
        self
    }

    pub(crate) fn shared_busy(&self, t: &Conn<'_>, a: i64, b: i64) -> lilith_store::Result<bool> {
        self.shared.as_ref().map_or(Ok(false), |f| f(t, a, b))
    }

    /// Why `span` cannot be taken at `now` (request `skip` aside); `None` = free.
    pub(crate) fn guard(
        &self,
        t: &Conn<'_>,
        r: &ReqRules,
        now: i64,
        span: (i64, i64),
        skip: &str,
        ok: Allow,
    ) -> lilith_store::Result<Option<IntakeError>> {
        if !ok.overlap && self.overlaps(t, r, now, span, skip)? {
            return Ok(Some(IntakeError::Taken));
        }
        if ok.short {
            return Ok(None);
        }
        Ok(r.long_enough(span.0, span.1).err())
    }

    fn overlaps(
        &self,
        t: &Conn<'_>,
        r: &ReqRules,
        now: i64,
        span: (i64, i64),
        skip: &str,
    ) -> lilith_store::Result<bool> {
        let (a, b) = (
            span.0.saturating_sub(r.buffer_ms),
            span.1.saturating_add(r.buffer_ms),
        );
        Ok(tx::clash(t, now, span, r.buffer_ms, skip)? || self.shared_busy(t, a, b)?)
    }

    /// Is `[start, end)`, buffer added, held, accepted or booked here right now? The other
    /// direction of [`Shared`]: the other booker asks inside its own write transaction.
    pub fn taken(&self, start_ms: i64, end_ms: i64) -> Result<bool> {
        let (r, now) = (self.req_rules(), self.now());
        Ok(self
            .store
            .read(|t| tx::clash(t, now, (start_ms, end_ms), r.buffer_ms, ""))?)
    }
}
