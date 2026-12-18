//! Stock ledger internals, run inside a caller's `BEGIN IMMEDIATE` transaction.

use lilith_store::{Conn, Ulid};

use crate::catalog::unknown;
use crate::error::{CommerceError, Tx};
use crate::stock::Level;

pub(crate) fn short(variant: Ulid, available: i64, asked: i64) -> CommerceError {
    let variant = variant.to_string();
    CommerceError::Insufficient {
        variant,
        available,
        asked,
    }
}

pub(crate) fn exists(t: &Conn<'_>, variant: Ulid) -> lilith_store::Result<bool> {
    Ok(
        t.opt::<(String,)>("SELECT sku FROM commerce_variants WHERE id = ?1", [variant])?
            .is_some(),
    )
}

pub(crate) fn mv(
    t: &Conn<'_>,
    v: Ulid,
    kind: &str,
    n: i64,
    res: Option<Ulid>,
    why: &str,
    now: i64,
) -> lilith_store::Result<()> {
    t.execute(
        "INSERT INTO commerce_stock_moves (variant_id, kind, qty, reservation_id, reason, at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        (v, kind, n, res, why, now),
    )
    .map(|_| ())
}

pub(crate) fn level_in(t: &Conn<'_>, variant: Ulid) -> lilith_store::Result<Level> {
    let sum = |kind: &str| -> lilith_store::Result<i64> {
        let sql = "SELECT COALESCE(SUM(qty), 0) FROM commerce_stock_moves WHERE variant_id = ?1 AND kind = ?2";
        Ok(t.one::<(i64,)>(sql, (variant, kind))?.0)
    };
    let (commit, release) = (sum("commit")?, sum("release")?);
    let on_hand = sum("receive")? + sum("adjust")? - commit;
    let reserved = sum("reserve")? - commit - release;
    Ok(Level {
        on_hand,
        reserved,
        available: on_hand - reserved,
    })
}

pub(crate) fn reserve_in(
    t: &Conn<'_>,
    v: Ulid,
    n: i64,
    order: Option<Ulid>,
    now: i64,
    exp: i64,
) -> Tx<Ulid> {
    if !exists(t, v)? {
        return Ok(Err(unknown("variant", v)));
    }
    let l = level_in(t, v)?;
    if l.available < n {
        return Ok(Err(short(v, l.available, n)));
    }
    let id = Ulid::new();
    t.execute(
        "INSERT INTO commerce_reservations (id, variant_id, qty, order_id, status, created_ms, expires_ms)
         VALUES (?1, ?2, ?3, ?4, 'reserved', ?5, ?6)",
        (id, v, n, order, now, exp),
    )?;
    mv(t, v, "reserve", n, Some(id), "reserved", now)?;
    Ok(Ok(id))
}

/// Close a live reservation as `committed` or `released` (one status change + one move).
pub(crate) fn close_in(t: &Conn<'_>, res: Ulid, to: &str, now: i64) -> Tx<()> {
    let row = t.opt::<(Ulid, i64, String)>(
        "SELECT variant_id, qty, status FROM commerce_reservations WHERE id = ?1",
        [res],
    )?;
    let Some((v, n, status)) = row else {
        return Ok(Err(unknown("reservation", res)));
    };
    if status != "reserved" {
        return Ok(Err(CommerceError::Closed {
            id: res.to_string(),
            status,
        }));
    }
    t.execute(
        "UPDATE commerce_reservations SET status = ?2, closed_ms = ?3 WHERE id = ?1",
        (res, to, now),
    )?;
    let kind = if to == "committed" {
        "commit"
    } else {
        "release"
    };
    mv(t, v, kind, n, Some(res), to, now)?;
    Ok(Ok(()))
}

/// Expire every live reservation past its deadline: status change + release move.
pub(crate) fn sweep(t: &Conn<'_>, now: i64) -> lilith_store::Result<usize> {
    let due = t.all::<(Ulid,)>(
        "SELECT id FROM commerce_reservations WHERE status = 'reserved' AND expires_ms <= ?1",
        [now],
    )?;
    for (id,) in &due {
        let _ = close_in(t, *id, "expired", now)?;
    }
    Ok(due.len())
}
