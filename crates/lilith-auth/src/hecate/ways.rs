//! Counting the ways in and scoring account health.

use lilith_store::{Conn, Ulid};

/// What a user can sign in with, plus their unused recovery codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WaysIn {
    pub passkeys: u32,
    pub passphrase: bool,
    pub recovery_left: u32,
}

impl WaysIn {
    /// Ways that sign in on their own (recovery codes only add a passkey).
    pub fn count(&self) -> u32 {
        self.passkeys + u32::from(self.passphrase)
    }

    /// 0-100: passkeys 40 (one) or 60 (two or more), a recovery set 30 (any left: 15
    /// under five), the passphrase 10 but only next to a passkey (alone it is the weak link).
    pub fn health(&self) -> u8 {
        let keys = match self.passkeys {
            0 => 0,
            1 => 40,
            _ => 60,
        };
        let rec = match self.recovery_left {
            0 => 0,
            1..=4 => 15,
            _ => 30,
        };
        let pass = if self.passphrase && self.passkeys > 0 {
            10
        } else {
            0
        };
        (keys + rec + pass).min(100)
    }
}

/// Count `user`'s ways in on `c` (needs the passkey and setup tables).
pub fn ways_in(c: &Conn<'_>, user: Ulid) -> lilith_store::Result<WaysIn> {
    let (passkeys,): (u32,) = c.one(
        "SELECT count(*) FROM passkeys WHERE user_id = ?1 AND revoked_at IS NULL",
        [user],
    )?;
    let (recovery_left,): (u32,) = c.one(
        "SELECT count(*) FROM recovery_codes WHERE user_id = ?1 AND used_ms IS NULL",
        [user],
    )?;
    #[cfg(feature = "passphrase")]
    let passphrase = c
        .one::<(bool,)>(
            "SELECT EXISTS (SELECT 1 FROM passphrases WHERE user_id = ?1 AND removed_ms IS NULL)",
            [user],
        )?
        .0;
    #[cfg(not(feature = "passphrase"))]
    let passphrase = false;
    Ok(WaysIn {
        passkeys,
        passphrase,
        recovery_left,
    })
}
