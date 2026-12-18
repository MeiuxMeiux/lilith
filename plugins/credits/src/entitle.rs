//! Entitlements: (holder, feature) rows granted by a purchase or an admin. History is
//! kept: a revoke is a new row, and the newest row decides. An expired grant row is a
//! lapse; it refuses new reserves that need it and changes nothing else.

use lilith_store::Conn;

use crate::credits::Credits;
use crate::model::{Holder, Source};
use crate::{sql_int, CreditError, Result};

impl Credits {
    /// Grant `feature` to `h` until `expires_ms` (None: until revoked). `by` is the actor.
    pub fn entitle(
        &self,
        h: &Holder,
        feature: &str,
        source: Source,
        expires_ms: Option<u64>,
        by: &str,
    ) -> Result<()> {
        let exp = expires_ms.map(sql_int).transpose()?;
        self.append(h, feature, "grant", source, exp, by)
    }

    /// Revoke `feature` from `h` (a new row; earlier rows stay as history).
    pub fn revoke(&self, h: &Holder, feature: &str, source: Source, by: &str) -> Result<()> {
        self.append(h, feature, "revoke", source, None, by)
    }

    /// Whether `h` holds a live entitlement for `feature` now.
    pub fn entitled(&self, h: &Holder, feature: &str) -> Result<bool> {
        let now = self.now()?;
        Ok(self.store.read(|t| live(t, h.key(), feature, now))?)
    }

    fn append(
        &self,
        h: &Holder,
        feature: &str,
        action: &str,
        source: Source,
        exp: Option<i64>,
        by: &str,
    ) -> Result<()> {
        if feature.is_empty() || by.is_empty() {
            return Err(CreditError::Invalid(
                "feature and actor are required".into(),
            ));
        }
        let now = self.now()?;
        self.store.write(|t| {
            t.execute(
                "INSERT INTO credits_entitlements
                 (holder, feature, action, source, expires_ms, set_ms, set_by)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                (h.key(), feature, action, source.as_str(), exp, now, by),
            )
        })?;
        Ok(())
    }
}

/// The newest row for (holder, feature) is a grant that has not expired.
pub(crate) fn live(
    t: &Conn<'_>,
    holder: &str,
    feature: &str,
    now: i64,
) -> lilith_store::Result<bool> {
    let row = t.opt::<(String, Option<i64>)>(
        "SELECT action, expires_ms FROM credits_entitlements
         WHERE holder = ?1 AND feature = ?2 ORDER BY seq DESC LIMIT 1",
        (holder, feature),
    )?;
    Ok(matches!(row, Some((a, exp)) if a == "grant" && exp.is_none_or(|e| e > now)))
}
