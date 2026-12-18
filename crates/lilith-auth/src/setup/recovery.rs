//! Recovery codes: shown once, argon2id-hashed, each usable once, sets replaced
//! additively (old codes marked used with `replaced = 1`, never deleted). A code can
//! add a passkey ([`add`]); it never starts a session.

use lilith_store::{Store, Ulid};

#[path = "recovery_add.rs"]
mod add;

use add::check;

use super::ceremony::in_tx;
use super::kdf::{self, COST, LEN, SELECTOR};
use super::token::random;
use super::{AuditHook, Error, Event, Result, Setup, RECOVERY_CODES};
use crate::rbac;
use crate::session::Session;

/// A fresh recovery set. Show `codes` once; `Debug` hides them.
#[derive(Clone)]
pub struct RecoveryCodes {
    pub set: Ulid,
    pub codes: Vec<String>,
}

impl std::fmt::Debug for RecoveryCodes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecoveryCodes")
            .field("set", &self.set)
            .field("count", &self.codes.len())
            .finish_non_exhaustive()
    }
}

/// One code ready to store: (plain code, selector, salt, hash).
type Row = (String, String, [u8; 16], [u8; 32]);

fn fresh_rows() -> Result<Vec<Row>> {
    (0..RECOVERY_CODES)
        .map(|_| {
            let code = kdf::code(&random::<LEN>()?);
            let salt = random::<16>()?;
            let hash = kdf::hash(&code, &salt, COST.0, COST.1)?;
            let sel = code[..SELECTOR].to_string();
            Ok((code, sel, salt, hash))
        })
        .collect()
}

impl Setup {
    /// Replace the signed-in user's recovery set (needs step-up). Returns the codes to
    /// show once, grouped for display.
    pub fn generate_recovery(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        s: &Session,
    ) -> Result<RecoveryCodes> {
        if !s.stepped_up() {
            return Err(Error::StepUp);
        }
        let set = Ulid::new();
        for _ in 0..3 {
            let rows = fresh_rows()?;
            let now = self.now();
            let stored = in_tx(store, |c| {
                rbac::role_of(c, s.user)?;
                for (_, sel, ..) in &rows {
                    let sql = "SELECT EXISTS (SELECT 1 FROM recovery_codes WHERE selector = ?1)";
                    if c.one::<(bool,)>(sql, [sel])?.0 {
                        return Ok(false);
                    }
                }
                let replaced = c.execute(
                    "UPDATE recovery_codes SET used_ms = ?2, replaced = 1
                     WHERE user_id = ?1 AND used_ms IS NULL",
                    (s.user, now),
                )?;
                for (_, sel, salt, hash) in &rows {
                    c.execute(
                        "INSERT INTO recovery_codes (id, user_id, set_id, selector, salt, hash,
                         kdf_m, kdf_t, created_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                        (
                            Ulid::new(),
                            s.user,
                            set,
                            sel,
                            &salt[..],
                            &hash[..],
                            COST.0,
                            COST.1,
                            now,
                        ),
                    )?;
                }
                let ev = Event::RecoveryGenerated {
                    user: s.user,
                    set,
                    count: rows.len(),
                    replaced,
                };
                hook.record(c, &ev)?;
                Ok(true)
            })?;
            if stored {
                let codes = rows.iter().map(|r| kdf::display(&r.0)).collect();
                return Ok(RecoveryCodes { set, codes });
            }
        }
        Err(Error::Random("recovery selector collisions".into()))
    }

    /// Use one recovery code; returns its live user. Unknown, wrong and used codes all
    /// fail alike ([`Error::BadCode`]). The caller decides what recovery then allows.
    pub fn use_recovery(&self, store: &Store, hook: &dyn AuditHook, input: &str) -> Result<Ulid> {
        let (id, user, _) = check(store, input)?;
        let now = self.now();
        in_tx(store, |c| {
            rbac::role_of(c, user)?;
            let n = c.execute(
                "UPDATE recovery_codes SET used_ms = ?2 WHERE id = ?1 AND used_ms IS NULL",
                (id, now),
            )?;
            if n != 1 {
                return Err(Error::BadCode);
            }
            hook.record(c, &Event::RecoveryUsed { user, code: id })?;
            Ok(user)
        })
    }
}
