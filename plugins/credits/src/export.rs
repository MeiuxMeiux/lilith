//! Export: every credits row a holder has, read-only. Works the same whether or not
//! the holder has lapsed (no balance, expired entitlement): a lapse never locks reads.

use crate::credits::Credits;
use crate::model::Holder;
use crate::{unsigned, Result};

/// A grant: (kind, units, created_ms, expires_ms).
pub type GrantRow = (String, u64, i64, Option<i64>);
/// A hold: (feature, units, status, created_ms).
pub type HoldRow = (String, u64, String, i64);
/// An entitlement row: (feature, action, set_ms, expires_ms).
pub type EntitlementRow = (String, String, i64, Option<i64>);

/// Everything credits stores for one holder, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Export {
    pub grants: Vec<GrantRow>,
    pub holds: Vec<HoldRow>,
    pub entitlements: Vec<EntitlementRow>,
}

impl Credits {
    /// The holder's full history. A read transaction: it never writes or locks rows.
    pub fn export(&self, h: &Holder) -> Result<Export> {
        let k = h.key();
        Ok(self.store.read(|t| {
            let grants = t.all::<(String, i64, i64, Option<i64>)>(
                "SELECT kind, units, created_ms, expires_ms FROM credits_grants
                 WHERE holder = ?1 ORDER BY created_ms, id",
                [k],
            )?;
            let holds = t.all::<(String, i64, String, i64)>(
                "SELECT feature, units, status, created_ms FROM credits_holds
                 WHERE holder = ?1 ORDER BY created_ms, id",
                [k],
            )?;
            let entitlements = t.all::<EntitlementRow>(
                "SELECT feature, action, set_ms, expires_ms FROM credits_entitlements
                 WHERE holder = ?1 ORDER BY seq",
                [k],
            )?;
            Ok(Export {
                grants: grants
                    .into_iter()
                    .map(|(a, u, c, e)| (a, unsigned(u), c, e))
                    .collect(),
                holds: holds
                    .into_iter()
                    .map(|(f, u, s, c)| (f, unsigned(u), s, c))
                    .collect(),
                entitlements,
            })
        })?)
    }
}
