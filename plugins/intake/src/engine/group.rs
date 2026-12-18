//! Group bookings (BK-05): one booking holds a party; capacity is counted in people, a
//! full booking goes to the waitlist when the preset allows, and people can drop later.

use serde::Serialize;

use super::rules::Rules;
use super::{EngineError, Result};

/// Where a party landed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Placed {
    Confirmed,
    Waitlisted,
}

/// A party size inside the preset's min..=max.
pub fn check_party(r: &Rules, size: u32) -> Result<()> {
    let (lo, hi) = (
        r.min_party.unwrap_or(1).max(1),
        r.max_party.unwrap_or(u32::MAX),
    );
    if size < lo || size > hi {
        return Err(EngineError::Invalid(format!(
            "party of {size}: {lo} to {hi}"
        )));
    }
    Ok(())
}

/// Place a party of `size` when `taken` people already hold places.
pub fn place(r: &Rules, taken: u32, size: u32) -> Result<Placed> {
    check_party(r, size)?;
    let cap = r.capacity.unwrap_or(u32::MAX);
    if taken.saturating_add(size) <= cap {
        Ok(Placed::Confirmed)
    } else if r.waitlist.unwrap_or(false) {
        Ok(Placed::Waitlisted)
    } else {
        Err(EngineError::Invalid(format!(
            "only {} places left",
            cap.saturating_sub(taken)
        )))
    }
}

/// Partial cancel: `drop` people leave a party of `size`. The party may not fall under
/// the minimum (cancel the whole booking instead).
pub fn shrink(r: &Rules, size: u32, drop: u32) -> Result<u32> {
    if drop == 0 || drop >= size {
        return Err(EngineError::Invalid(
            "drop 1 to size - 1; else cancel".into(),
        ));
    }
    let left = size - drop;
    check_party(r, left)?;
    Ok(left)
}
