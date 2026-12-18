//! Order row helpers, run inside a caller's transaction: draft lines, state, events.

use lilith_store::{Conn, Ulid};

use crate::machine::State;

/// Newest non-zero qty per variant in a draft, in first-added order.
pub(crate) fn draft_lines(t: &Conn<'_>, order: Ulid) -> lilith_store::Result<Vec<(Ulid, i64)>> {
    t.all(
        "SELECT d.variant_id, d.qty FROM commerce_draft_lines d
         WHERE d.order_id = ?1 AND d.qty > 0 AND d.seq = (SELECT MAX(seq) FROM commerce_draft_lines
           WHERE order_id = d.order_id AND variant_id = d.variant_id)
         ORDER BY (SELECT MIN(seq) FROM commerce_draft_lines
           WHERE order_id = d.order_id AND variant_id = d.variant_id)",
        [order],
    )
}

pub(crate) fn state_of(t: &Conn<'_>, order: Ulid) -> lilith_store::Result<Option<State>> {
    let s = t.opt::<(String,)>("SELECT state FROM commerce_orders WHERE id = ?1", [order])?;
    Ok(s.and_then(|(s,)| State::parse(&s)))
}

pub(crate) fn set_state(
    t: &Conn<'_>,
    order: Ulid,
    from: State,
    to: State,
    now: i64,
) -> lilith_store::Result<()> {
    t.execute(
        "UPDATE commerce_orders SET state = ?2 WHERE id = ?1",
        (order, to.as_str()),
    )?;
    event(t, order, "state", Some(from.as_str()), to.as_str(), now)
}

pub(crate) fn event(
    t: &Conn<'_>,
    order: Ulid,
    field: &str,
    from: Option<&str>,
    to: &str,
    now: i64,
) -> lilith_store::Result<()> {
    t.execute(
        "INSERT INTO commerce_order_events (order_id, field, from_v, to_v, at_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
        (order, field, from, to, now),
    )
    .map(|_| ())
}
