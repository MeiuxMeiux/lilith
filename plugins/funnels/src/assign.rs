//! Sticky variant assignment. The key is the vault's MAC over the step and a
//! first-party id (a cookie value the host sets), never an IP or user agent, so the
//! same visitor lands on the same variant while the live set and weights stay put.

use crate::book::Book;
use crate::error::{invalid, Error, Result};
use crate::model::{Variant, VariantState};

/// MAC domain for assignment (separate from lead duplicates).
pub const DOMAIN: &str = "funnels.variant";

/// Pick from the live, weighted variants by `key`; None when nothing is live.
pub fn pick<'a>(variants: &'a [Variant], key: &[u8; 32]) -> Option<&'a Variant> {
    let live = || {
        variants
            .iter()
            .filter(|v| v.state == VariantState::Live && v.weight > 0)
    };
    let total: u64 = live().map(|v| v.weight as u64).sum();
    if total == 0 {
        return None;
    }
    let mut head = [0u8; 8];
    head.copy_from_slice(&key[..8]);
    let mut at = u64::from_be_bytes(head) % total;
    for v in live() {
        let w = v.weight as u64;
        if at < w {
            return Some(v);
        }
        at -= w;
    }
    None
}

impl Book {
    /// The variant of `step` that `visitor` (a first-party id, 8..=128 bytes) sees.
    pub fn assign(&self, step: &str, visitor: &str) -> Result<Option<Variant>> {
        if !(8..=128).contains(&visitor.len()) {
            return invalid("first-party id");
        }
        let data = format!("{step}\0{visitor}");
        let key = self
            .sealer
            .mac(DOMAIN, data.as_bytes())
            .map_err(Error::Seal)?;
        let all = self.variants(step)?;
        Ok(pick(&all, &key).cloned())
    }
}
