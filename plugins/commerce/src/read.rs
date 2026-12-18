//! Order read model: state, payment status and the frozen sale snapshot.

use lilith_pay::{Money, Status as Pay};
use lilith_store::{Conn, FromRow, Row, Ulid};

use crate::catalog::unknown;
use crate::error::Result;
use crate::machine::{parse_pay, State};
use crate::model::Commerce;
use crate::options::{decode, Options};

/// One snapshot line, as copied at place time. Catalog edits never change it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaleLine {
    pub sku: String,
    pub title: String,
    pub options: Options,
    pub category: String,
    pub tax_group: String,
    pub unit: Money,
    pub qty: i64,
}

impl FromRow for SaleLine {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            sku: r.get(0)?,
            title: r.get(1)?,
            options: decode(&r.get::<_, String>(2)?),
            category: r.get(3)?,
            tax_group: r.get(4)?,
            unit: Money(r.get(5)?),
            qty: r.get(6)?,
        })
    }
}

/// An order. Fields are private: state and payment change only through the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    pub(crate) id: Ulid,
    pub(crate) state: State,
    pub(crate) pay: Option<Pay>,
    pub(crate) lines: Vec<SaleLine>,
}

#[rustfmt::skip] // one-line read-only getters
impl Order {
    pub fn id(&self) -> Ulid { self.id }
    pub fn state(&self) -> State { self.state }
    pub fn pay(&self) -> Option<Pay> { self.pay }
    pub fn lines(&self) -> &[SaleLine] { &self.lines }
}

impl Order {
    /// Sum of unit * qty over the snapshot, in cents (overflow is an error).
    pub fn total(&self) -> Result<Money> {
        let mut sum = Money(0);
        for l in &self.lines {
            let line = l
                .unit
                .0
                .checked_mul(l.qty)
                .ok_or_else(|| crate::CommerceError::Invalid("line total overflows".into()))?;
            sum = sum.checked_add(Money(line))?;
        }
        Ok(sum)
    }
}

/// One appended order event: a state or payment change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub field: String,
    pub from: Option<String>,
    pub to: String,
    pub at_ms: i64,
}

impl Commerce {
    pub fn order(&self, id: Ulid) -> Result<Order> {
        self.store
            .read(|t| order_in(t, id))?
            .ok_or_else(|| unknown("order", id))
    }

    /// Every event of an order, oldest first.
    pub fn events(&self, id: Ulid) -> Result<Vec<Event>> {
        let rows = self.store.read(|t| {
            t.all::<(String, Option<String>, String, i64)>(
                "SELECT field, from_v, to_v, at_ms FROM commerce_order_events
                 WHERE order_id = ?1 ORDER BY seq",
                [id],
            )
        })?;
        let ev = |(field, from, to, at_ms)| Event {
            field,
            from,
            to,
            at_ms,
        };
        Ok(rows.into_iter().map(ev).collect())
    }
}

/// An order with its snapshot, inside a caller's transaction.
pub(crate) fn order_in(t: &Conn<'_>, id: Ulid) -> lilith_store::Result<Option<Order>> {
    let row = t.opt::<(String, Option<String>)>(
        "SELECT state, pay_status FROM commerce_orders WHERE id = ?1",
        [id],
    )?;
    let Some((state, pay)) = row else {
        return Ok(None);
    };
    let lines = t.all::<SaleLine>(
        "SELECT sku, title, options, category, tax_group, unit_cents, qty
         FROM commerce_order_lines WHERE order_id = ?1 ORDER BY line_no",
        [id],
    )?;
    let state = State::parse(&state).unwrap_or(State::Draft);
    let pay = pay.as_deref().and_then(parse_pay);
    Ok(Some(Order {
        id,
        state,
        pay,
        lines,
    }))
}
