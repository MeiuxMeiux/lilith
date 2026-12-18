//! Honeypot and time trap for public forms. The form carries a stateless token
//! `<issued_ms>.<mac>`; a hidden honeypot field must come back empty, and the
//! submission must arrive no sooner than `min_ms` and no later than `max_ms`.

use super::clock::Clock;
use super::key::{ct_eq, hex, Salt};
use std::sync::Arc;

/// Why a form submission was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormReject {
    /// The honeypot field was filled in.
    Honeypot,
    /// Submitted faster than a person could.
    TooFast,
    /// The token is too old.
    Stale,
    /// The token is missing, malformed or forged.
    Invalid,
}

/// Issues and checks form tokens.
#[derive(Clone)]
pub struct FormGuard {
    salt: Salt,
    clock: Arc<dyn Clock>,
    min_ms: u64,
    max_ms: u64,
}

impl FormGuard {
    /// Guard with the given window, e.g. 2 s minimum and 1 h maximum.
    pub fn new(salt: Salt, clock: Arc<dyn Clock>, min_ms: u64, max_ms: u64) -> Self {
        Self {
            salt,
            clock,
            min_ms,
            max_ms,
        }
    }

    fn mac(&self, issued: u64) -> String {
        hex(&self.salt.digest("form", issued.to_string().as_bytes())[..16])
    }

    /// Token to embed in the rendered form.
    pub fn issue(&self) -> String {
        let now = self.clock.now_ms();
        format!("{now}.{}", self.mac(now))
    }

    /// Check a submission: its token and the honeypot field's value.
    pub fn check(&self, token: &str, honeypot: &str) -> Result<(), FormReject> {
        if !honeypot.is_empty() {
            return Err(FormReject::Honeypot);
        }
        let (ts, mac) = token.split_once('.').ok_or(FormReject::Invalid)?;
        let issued: u64 = ts.parse().map_err(|_| FormReject::Invalid)?;
        if !ct_eq(mac.as_bytes(), self.mac(issued).as_bytes()) {
            return Err(FormReject::Invalid);
        }
        let now = self.clock.now_ms();
        let Some(elapsed) = now.checked_sub(issued) else {
            return Err(FormReject::Invalid);
        };
        if elapsed < self.min_ms {
            return Err(FormReject::TooFast);
        }
        if elapsed > self.max_ms {
            return Err(FormReject::Stale);
        }
        Ok(())
    }
}

impl std::fmt::Debug for FormGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormGuard")
            .field("min_ms", &self.min_ms)
            .field("max_ms", &self.max_ms)
            .finish_non_exhaustive()
    }
}
