//! Stock ledger: append-only moves (receive, reserve, commit, release, adjust). Levels
//! are derived sums. Reserve runs inside `BEGIN IMMEDIATE` and refuses to go below zero,
//! so concurrent reserves never oversell. Reservations expire by status change (plus a
//! `release` move with reason `expired`), swept at the start of every stock write.

use lilith_store::{Conn, Ulid};

use crate::catalog::unknown;
use crate::error::{invalid, qty, refuse, Result, Tx};
use crate::model::Commerce;

/// Derived stock for one variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    /// Received + adjusted - committed.
    pub on_hand: i64,
    /// Live reservations: reserved - committed - released.
    pub reserved: i64,
    /// What a new reserve may take: on_hand - reserved. Never negative.
    pub available: i64,
}

pub(crate) use crate::ledger::{close_in, exists, level_in, mv, reserve_in, short, sweep};

impl Commerce {
    /// Goods in. `qty` >= 1.
    pub fn receive(&self, variant: Ulid, n: u32, reason: &str) -> Result<()> {
        self.store
            .write(|t| self.receive_in(t, variant, n, reason))?
    }

    /// A counted correction (damage, recount). Refused if it would push available below 0.
    pub fn adjust(&self, variant: Ulid, delta: i64, reason: &str) -> Result<()> {
        self.store
            .write(|t| self.adjust_in(t, variant, delta, reason))?
    }

    /// [`Commerce::receive`] inside the caller's write transaction.
    pub(crate) fn receive_in(&self, t: &Conn<'_>, variant: Ulid, n: u32, reason: &str) -> Tx<()> {
        let n = refuse!(qty(n));
        self.move_in(t, variant, "receive", n, reason)
    }

    /// [`Commerce::adjust`] inside the caller's write transaction.
    pub(crate) fn adjust_in(
        &self,
        t: &Conn<'_>,
        variant: Ulid,
        delta: i64,
        reason: &str,
    ) -> Tx<()> {
        if delta == 0 || reason.trim().is_empty() {
            return Ok(invalid("adjust needs a non-zero delta and a reason"));
        }
        self.move_in(t, variant, "adjust", delta, reason)
    }

    fn move_in(&self, t: &Conn<'_>, variant: Ulid, kind: &str, delta: i64, reason: &str) -> Tx<()> {
        let now = refuse!(self.now());
        sweep(t, now)?;
        let l = level_in(t, variant)?;
        if !exists(t, variant)? {
            return Ok(Err(unknown("variant", variant)));
        }
        if l.available + delta < 0 {
            return Ok(Err(short(variant, l.available, -delta)));
        }
        mv(t, variant, kind, delta, None, reason, now)?;
        Ok(Ok(()))
    }

    /// Hold `n` units until commit, release or expiry; refused if not available.
    pub fn reserve(&self, variant: Ulid, n: u32) -> Result<Ulid> {
        let n = qty(n)?;
        let now = self.now()?;
        let exp = self.expiry(now)?;
        self.store.write(|t| {
            sweep(t, now)?;
            reserve_in(t, variant, n, None, now, exp)
        })?
    }

    /// Reserved -> committed (the units leave on_hand).
    pub fn commit(&self, res: Ulid) -> Result<()> {
        self.close(res, "committed")
    }

    /// Reserved -> released (the units return to available).
    pub fn release(&self, res: Ulid) -> Result<()> {
        self.close(res, "released")
    }

    fn close(&self, res: Ulid, to: &str) -> Result<()> {
        let now = self.now()?;
        self.store.write(|t| {
            sweep(t, now)?;
            close_in(t, res, to, now)
        })?
    }

    /// Current level (expired reservations are swept first, so this is a write).
    pub fn level(&self, variant: Ulid) -> Result<Level> {
        let now = self.now()?;
        Ok(self.store.write(|t| {
            sweep(t, now)?;
            level_in(t, variant)
        })?)
    }
}
