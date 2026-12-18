//! Running fulfilment: staff start, set tracking and complete an order through the
//! driver chosen at checkout. Each step is one all-or-nothing transaction that moves
//! the order machine only by its `fulfil` / `complete` transitions and appends a
//! `commerce_fulfilment_events` row.

use lilith_store::{Conn, Ulid};

use crate::atomic::atomic;
use crate::error::{invalid, refuse, CommerceError, Result, Tx};
use crate::fulfil::{Drivers, Record};
use crate::machine::{next, Action};
use crate::model::Commerce;
use crate::orders::{set_state, state_of};
use crate::read::order_in;
use crate::revs::unknown;

impl Commerce {
    /// paid -> fulfilling. Returns the driver's detail (a pickup code, or empty).
    pub fn fulfil_start(&self, order: Ulid, d: &Drivers) -> Result<String> {
        self.fulfil_step(order, d, Action::Fulfil, "")
    }

    /// fulfilling -> fulfilled, if the driver accepts `proof` (e.g. the pickup code).
    pub fn fulfil_complete(&self, order: Ulid, d: &Drivers, proof: &str) -> Result<()> {
        self.fulfil_step(order, d, Action::Complete, proof)
            .map(|_| ())
    }

    /// Staff set (or replace) the tracking text of a fulfilling order.
    pub fn set_tracking(&self, order: Ulid, text: &str) -> Result<()> {
        atomic(&self.store, |t| self.set_tracking_in(t, order, text))
    }

    /// [`Commerce::set_tracking`] inside the caller's write transaction.
    pub(crate) fn set_tracking_in(&self, t: &Conn<'_>, order: Ulid, text: &str) -> Tx<()> {
        let text = text.trim();
        if text.is_empty() || text.len() > 200 || text.contains('\n') {
            return Ok(invalid("tracking text must be one line of 1..=200 bytes"));
        }
        let now = refuse!(self.now());
        {
            let (rec, completed) = refuse!(record_in(t, order)?);
            if rec.started.is_none() || completed {
                return Ok(Err(CommerceError::Invalid(
                    "order is not fulfilling".into(),
                )));
            }
            fevent(t, order, &rec.driver, "tracking", text, now)?;
            Ok(Ok(()))
        }
    }

    /// What has been recorded for the order's fulfilment.
    pub fn fulfilment(&self, order: Ulid) -> Result<Record> {
        Ok(self.store.read(|t| record_in(t, order))??.0)
    }

    fn fulfil_step(&self, order: Ulid, d: &Drivers, action: Action, proof: &str) -> Result<String> {
        atomic(&self.store, |t| self.fulfil_in(t, order, d, action, proof))
    }

    /// One fulfilment step (`Fulfil` or `Complete`) inside the caller's transaction.
    pub(crate) fn fulfil_in(
        &self,
        t: &Conn<'_>,
        order: Ulid,
        d: &Drivers,
        action: Action,
        proof: &str,
    ) -> Tx<String> {
        let now = refuse!(self.now());
        {
            let from = refuse!(state_of(t, order)?.ok_or_else(|| unknown("order", order)));
            let step = refuse!(next(from, action));
            if step.needs_pay.is_some() {
                return Ok(Err(CommerceError::Invalid("step needs payment".into())));
            }
            let (rec, _) = refuse!(record_in(t, order)?);
            let o = refuse!(order_in(t, order)?.ok_or_else(|| unknown("order", order)));
            let driver = refuse!(d.get(&rec.driver));
            let (kind, detail) = match action {
                Action::Fulfil => ("started", refuse!(driver.start(&o))),
                _ => {
                    refuse!(driver.complete(&o, &rec, proof));
                    ("completed", String::new())
                }
            };
            set_state(t, order, from, step.to, now)?;
            fevent(t, order, &rec.driver, kind, &detail, now)?;
            Ok(Ok(detail))
        }
    }
}

/// The record so far and whether it has completed.
fn record_in(t: &Conn<'_>, order: Ulid) -> Tx<(Record, bool)> {
    let rows = t.all::<(String, String, String)>(
        "SELECT driver, kind, detail FROM commerce_fulfilment_events WHERE order_id = ?1
         ORDER BY seq",
        [order],
    )?;
    let Some(driver) = rows.first().map(|r| r.0.clone()) else {
        return Ok(Err(unknown("fulfilment", order)));
    };
    let mut rec = Record {
        driver,
        ..Record::default()
    };
    let mut completed = false;
    for (_, kind, detail) in rows {
        match kind.as_str() {
            "started" => rec.started = Some(detail),
            "tracking" => rec.tracking = Some(detail),
            "completed" => completed = true,
            _ => {}
        }
    }
    Ok(Ok((rec, completed)))
}

fn fevent(
    t: &Conn<'_>,
    o: Ulid,
    driver: &str,
    kind: &str,
    detail: &str,
    now: i64,
) -> lilith_store::Result<()> {
    t.execute(
        "INSERT INTO commerce_fulfilment_events (order_id, driver, kind, detail, at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        (o, driver, kind, detail, now),
    )
    .map(|_| ())
}
