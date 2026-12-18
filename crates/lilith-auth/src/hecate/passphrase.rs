//! The optional passphrase: argon2id per user, step-up to set or remove, lock on repeats.
//! Rows are never deleted: removal stamps `removed_ms`, a new passphrase overwrites.

use std::sync::Arc;

use lilith_store::{Store, Ulid};
use unicode_normalization::UnicodeNormalization;

use super::{ways_in, Error, Policy, Result, MAX_LEN};
use crate::session::Session;
use crate::setup::kdf::{self, COST};
use crate::setup::token::random;
use crate::webauthn::Clock;

/// The passphrase service: one per site, cheap to clone.
#[derive(Debug, Clone)]
pub struct Passphrases {
    pub policy: Policy,
    clock: Arc<dyn Clock>,
}

type Row = (Vec<u8>, Vec<u8>, u32, u32);

/// The most times a repeat lock doubles `lock_ms` (15 min default -> 16 h at most).
pub const MAX_DOUBLINGS: i64 = 6;

/// What the booking transaction found: no live row, a live lock, or a booked try.
enum Booked {
    Absent,
    Locked,
    Try(Row),
}

impl Passphrases {
    pub fn new(policy: Policy, clock: Arc<dyn Clock>) -> Self {
        Self { policy, clock }
    }

    fn check(&self, phrase: &str) -> Result<String> {
        if !self.policy.passphrase {
            return Err(Error::Disabled);
        }
        let p: String = phrase.nfkc().collect();
        match p.chars().count() {
            n if n < self.policy.min_len => Err(Error::TooShort(self.policy.min_len)),
            n if n > MAX_LEN => Err(Error::TooLong),
            _ => Ok(p),
        }
    }

    /// Set (or replace) the signed-in user's passphrase. Needs a fresh step-up.
    pub fn set(&self, store: &Store, s: &Session, phrase: &str) -> Result<()> {
        let p = self.check(phrase)?;
        if !s.stepped_up() {
            return Err(Error::StepUp);
        }
        let salt = random::<16>()?;
        let hash = kdf::hash(&p, &salt, COST.0, COST.1)?;
        let by = format!("session:{}", s.id);
        let now = self.clock.now_ms();
        store.write(|c| {
            c.execute(
                "INSERT INTO passphrases (user_id, salt, hash, kdf_m, kdf_t, established_by, set_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT (user_id) DO UPDATE SET salt = ?2, hash = ?3, kdf_m = ?4, kdf_t = ?5,
                 established_by = ?6, set_ms = ?7, fails = 0, locked_until_ms = NULL, removed_ms = NULL",
                (s.user, &salt[..], &hash[..], COST.0, COST.1, by, now),
            )
            .map(|_| ())
        })?;
        Ok(())
    }

    /// Check `user`'s passphrase. A miss, a removed passphrase and a wrong one cost the
    /// same derivation and all answer [`Error::BadPassphrase`]; repeats lock the row.
    ///
    /// Race-free: one write transaction reads the lock and fail count and books the try
    /// as a fail *before* the derivation, so N concurrent guesses can never evaluate more
    /// than `max_fails` before the lock. A match then clears the count. Fails are never
    /// reset at a lock: every `max_fails`-th fail locks for `lock_ms` doubled per earlier
    /// lock (capped at [`MAX_DOUBLINGS`]), until a correct passphrase clears it.
    pub fn verify(&self, store: &Store, user: Ulid, phrase: &str) -> Result<()> {
        if !self.policy.passphrase {
            return Err(Error::Disabled);
        }
        let p: String = phrase.nfkc().take(MAX_LEN + 1).collect();
        let now = self.clock.now_ms();
        let max = i64::from(self.policy.max_fails.max(1));
        let lock_ms = self.policy.lock_ms;
        let booked: Booked = store.write(|c| {
            let live = "FROM passphrases WHERE user_id = ?1 AND removed_ms IS NULL";
            let row: Option<Row> =
                c.opt(&format!("SELECT salt, hash, kdf_m, kdf_t {live}"), [user])?;
            let state: Option<(i64, Option<i64>)> =
                c.opt(&format!("SELECT fails, locked_until_ms {live}"), [user])?;
            let (Some(row), Some((fails, until))) = (row, state) else {
                return Ok(Booked::Absent);
            };
            if until.is_some_and(|u| u > now) {
                return Ok(Booked::Locked);
            }
            let n = fails.saturating_add(1);
            let lock = (n % max == 0).then(|| {
                let shift = u32::try_from((n / max - 1).min(MAX_DOUBLINGS)).unwrap_or(0);
                now.saturating_add(lock_ms.saturating_mul(1 << shift))
            });
            let sql = "UPDATE passphrases SET fails = ?2, locked_until_ms = ?3 WHERE user_id = ?1";
            c.execute(sql, (user, n, lock))?;
            Ok(Booked::Try(row))
        })?;
        let (salt, want, m, t) = match booked {
            Booked::Locked => return Err(Error::Locked),
            Booked::Absent => (vec![0; 16], vec![], COST.0, COST.1),
            Booked::Try(row) => row,
        };
        let got = kdf::hash(&p, &salt, m, t)?;
        if !want.is_empty() && kdf::same(&got, &want) {
            store.write(|c| {
                let sql =
                    "UPDATE passphrases SET fails = 0, locked_until_ms = NULL WHERE user_id = ?1";
                c.execute(sql, [user]).map(|_| ())
            })?;
            return Ok(());
        }
        Err(Error::BadPassphrase)
    }

    /// Remove the signed-in user's passphrase (step-up). Refused when it is the last way in.
    pub fn remove(&self, store: &Store, s: &Session) -> Result<()> {
        if !s.stepped_up() {
            return Err(Error::StepUp);
        }
        let now = self.clock.now_ms();
        let mut last = false;
        store.write(|c| {
            if ways_in(c, s.user)?.passkeys == 0 {
                last = true;
                return Ok(());
            }
            let sql =
                "UPDATE passphrases SET removed_ms = ?2 WHERE user_id = ?1 AND removed_ms IS NULL";
            c.execute(sql, (s.user, now)).map(|_| ())
        })?;
        if last {
            return Err(Error::LastWayIn);
        }
        Ok(())
    }
}
