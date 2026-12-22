//! [`Intake`]: the handle over the store. Submit an inquiry, move it, read it back.
//! Quote, book and reads live in their own files; every write is one `BEGIN IMMEDIATE`.

use lilith_anansi::Verdict;
use lilith_store::{Store, Ulid};

use crate::error::{IntakeError, Result};
use crate::machine::{Action, Status};
use crate::model::{system_clock, Clock, NewInquiry, Settings};
use crate::model::{MAX_CONTACT, MAX_NEED, MAX_SOURCE};
use crate::rules::{rules_from, Rules};
use crate::tx;

/// Intake over one store, with the live settings source and a clock.
#[derive(Clone)]
pub struct Intake {
    pub(crate) store: Store,
    pub(crate) settings: Settings,
    clock: Clock,
    busy: Option<Busy>,
    pub(crate) shared: Option<crate::request::Shared>,
}

/// Outside busy time (the owner's own calendar): does `[start, end)` ms overlap any?
pub type Busy = std::sync::Arc<dyn Fn(i64, i64) -> bool + Send + Sync>;

impl std::fmt::Debug for Intake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Intake").finish_non_exhaustive()
    }
}

fn text(field: &str, v: &str, max: usize, empty_ok: bool) -> Result<()> {
    let n = v.chars().count();
    if (!empty_ok && v.trim().is_empty()) || n > max || v.chars().any(|c| c == '\0') {
        return Err(IntakeError::Invalid(format!(
            "{field}: 1..={max} characters"
        )));
    }
    Ok(())
}

impl Intake {
    /// Intake on the real clock.
    pub fn new(store: Store, settings: Settings) -> Self {
        Self::with_clock(store, settings, system_clock())
    }

    pub fn with_clock(store: Store, settings: Settings, clock: Clock) -> Self {
        Self {
            store,
            settings,
            clock,
            busy: None,
            shared: None,
        }
    }

    /// Days and requests that overlap `busy` are not offered (none set = nothing outside).
    pub fn with_busy(mut self, busy: Busy) -> Self {
        self.busy = Some(busy);
        self
    }

    /// Does `[start, end)` overlap outside busy time?
    pub(crate) fn busy_outside(&self, start_ms: i64, end_ms: i64) -> bool {
        self.busy.as_ref().is_some_and(|b| b(start_ms, end_ms))
    }

    /// `Taken` when `[start, end)` overlaps outside busy time.
    pub(crate) fn free(&self, start_ms: i64, end_ms: i64) -> Result<()> {
        match self.busy_outside(start_ms, end_ms) {
            true => Err(IntakeError::Taken),
            false => Ok(()),
        }
    }

    pub(crate) fn now(&self) -> i64 {
        (self.clock)()
    }

    /// The booking rules as saved right now (read on every call, never cached).
    pub fn rules(&self) -> Rules {
        rules_from((self.settings)().as_deref())
    }

    /// Store a submission. The bot verdict decides the first status: `Ham` is new,
    /// `Suspect` is new and flagged, `Spam`/`Tarpit` land in spam (kept, never dropped).
    pub fn submit(&self, n: &NewInquiry<'_>, verdict: Verdict) -> Result<Ulid> {
        text("contact", n.contact, MAX_CONTACT, false)?;
        text("need", n.need, MAX_NEED, false)?;
        text("source", n.source, MAX_SOURCE, true)?;
        let (status, flagged) = match verdict {
            Verdict::Ham => (Status::New, false),
            Verdict::Suspect => (Status::New, true),
            Verdict::Spam | Verdict::Tarpit => (Status::Spam, true),
        };
        let (id, now) = (Ulid::new(), self.now());
        self.store.write(|t| {
            t.execute(
                "INSERT INTO intake_inquiries
                 (id, contact, need, source, flagged, status, created_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                (
                    id,
                    n.contact,
                    n.need,
                    n.source,
                    flagged,
                    status.as_str(),
                    now,
                ),
            )?;
            tx::event(t, id, "submit", None, status, now)
        })?;
        Ok(id)
    }

    /// Close, mark spam or restore. Quote and book have their own methods (they carry
    /// a snapshot or a slot); asking for them here is refused as invalid.
    pub fn act(&self, id: Ulid, action: Action) -> Result<Status> {
        if matches!(action, Action::Quote | Action::Book) {
            return Err(IntakeError::Invalid(format!(
                "{} needs its own call",
                action.as_str()
            )));
        }
        let now = self.now();
        self.store.write(|t| {
            let step = match tx::plan(t, id, action) {
                Ok(s) => s,
                Err(e) => return Ok(Err(e)),
            };
            tx::apply(t, id, action, step, now)?;
            Ok(Ok(step.1))
        })?
    }
}
