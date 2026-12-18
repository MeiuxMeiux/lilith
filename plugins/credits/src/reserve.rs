//! Reserve: one `BEGIN IMMEDIATE` makes the entitlement check, the day caps, the
//! balance check and the hold atomic, so concurrent reserves never pass the last units
//! or a cap. A refusal only stops this reserve; it touches nothing the holder has.

use lilith_store::{Conn, Ulid};

use crate::credits::{available, Credits};
use crate::model::{Hold, Spend, DAY_MS};
use crate::{positive, sql_int, unsigned, CreditError, Result};

impl Credits {
    /// Hold `s.units` for `s.feature`, drawing oldest-expiring grants first, or refuse.
    pub fn reserve(&self, s: &Spend<'_>) -> Result<Hold> {
        let units = positive(s.units)?;
        if s.feature.is_empty() {
            return Err(CreditError::Invalid("empty feature".into()));
        }
        let now = self.now()?;
        let day = now / DAY_MS as i64;
        let expires = sql_int(unsigned(now).saturating_add(self.cfg.hold_ttl_ms))?;
        let key = s.holder.key();
        self.store.write(|t| {
            crate::settle::sweep(t, now)?;
            self.ensure_daily(t, s.holder, now)?;
            if s.needs_entitlement && !crate::entitle::live(t, key, s.feature, now)? {
                return Ok(Err(CreditError::NotEntitled(s.feature.into())));
            }
            if let Err(e) = self.caps(t, s, day) {
                return Ok(Err(e));
            }
            let grants = available(t, key, now)?;
            let have: u64 = grants.iter().map(|g| g.1).sum();
            if have < s.units {
                return Ok(Err(CreditError::Insufficient {
                    have,
                    asked: s.units,
                }));
            }
            let id = Ulid::new();
            t.execute(
                "INSERT INTO credits_holds
                 (id, holder, guest, feature, units, day, status, created_ms, expires_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'reserved', ?7, ?8)",
                (
                    id,
                    key,
                    s.holder.is_guest(),
                    s.feature,
                    units,
                    day,
                    now,
                    expires,
                ),
            )?;
            let mut need = s.units;
            for (grant, left) in grants {
                if need == 0 {
                    break;
                }
                let take = left.min(need);
                need -= take;
                t.execute(
                    "INSERT INTO credits_draws (hold_id, grant_id, units) VALUES (?1, ?2, ?3)",
                    (id, grant, i64::try_from(take).unwrap_or(i64::MAX)),
                )?;
            }
            Ok(Ok(Hold { id, units: s.units }))
        })?
    }

    /// Holder (member or guest) and global day caps; reserved + settled units count.
    fn caps(&self, t: &Conn<'_>, s: &Spend<'_>, day: i64) -> Result<()> {
        let (scope, cap) = if s.holder.is_guest() {
            ("guest", self.cfg.guest_day_cap)
        } else {
            ("member", self.cfg.member_day_cap)
        };
        let sum = "SELECT COALESCE(SUM(units), 0) FROM credits_holds
                   WHERE day = ?1 AND status IN ('reserved', 'settled')";
        let mine = t
            .one::<(i64,)>(&format!("{sum} AND holder = ?2"), (day, s.holder.key()))?
            .0;
        let all = t.one::<(i64,)>(sum, [day])?.0;
        for (scope, cap, used) in [
            (scope, cap, unsigned(mine)),
            ("global", self.cfg.global_day_cap, unsigned(all)),
        ] {
            if used.saturating_add(s.units) > cap {
                return Err(CreditError::CapReached {
                    scope,
                    cap,
                    used,
                    asked: s.units,
                });
            }
        }
        Ok(())
    }
}
