//! "Sent to client" tag (guardrail W8-04; a client credential was rotated twice on
//! 11-03/04 because a note said "unchanged" without checking).
//!
//! - [`Vault::mark_sent`] tags a live secret as handed to a client and records its
//!   fingerprint at that moment. The tag is permanent (no update, no delete: triggers).
//! - A tagged secret refuses any replace with a different value and any clear
//!   ([`VaultError::SentToClient`]). Rotating a sent credential means a new name, on
//!   purpose, by the owner. Re-putting the same value is not a rotation and is allowed.
//! - [`Vault::sent`] answers "is it unchanged since we sent it?" from the stored
//!   fingerprints, never from a note.

use lilith_store::Conn;

use crate::meta::check_name;
use crate::vault::Vault;
use crate::{now_ms, tx, Result, VaultError};

pub(crate) const V2: &str = "
CREATE TABLE vault_sent (
    name TEXT PRIMARY KEY REFERENCES vault_secrets (name),
    fingerprint TEXT NOT NULL CHECK (fingerprint <> ''),
    sent_ms INTEGER NOT NULL,
    note TEXT NOT NULL DEFAULT ''
);
CREATE TRIGGER vault_sent_no_update BEFORE UPDATE ON vault_sent
BEGIN SELECT RAISE(ABORT, 'sent tags are permanent'); END;
CREATE TRIGGER vault_sent_no_delete BEFORE DELETE ON vault_sent
BEGIN SELECT RAISE(ABORT, 'sent tags are permanent'); END;
";

/// What the vault knows about a sent secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentTag {
    pub sent_ms: i64,
    pub note: String,
    /// True when the stored value still has the fingerprint it had when it was sent.
    pub unchanged: bool,
}

/// Refuse a write to `name` that would leave it with fingerprint `fp` ("" = clear)
/// when it was sent to a client with a different one.
pub(crate) fn guard(c: &Conn<'_>, name: &str, fp: &str) -> Result<()> {
    let q = "SELECT fingerprint FROM vault_sent WHERE name = ?1";
    match c.opt::<(String,)>(q, [name])? {
        Some((sent,)) if sent != fp => Err(VaultError::SentToClient),
        _ => Ok(()),
    }
}

impl Vault {
    /// Tag the live secret `name` as sent to a client (idempotent; the first tag wins).
    pub fn mark_sent(&self, name: &str, note: &str) -> Result<SentTag> {
        check_name(name)?;
        if note.len() > 200 {
            return Err(VaultError::Invalid("note must be <= 200 bytes"));
        }
        tx::write(&self.store, |c| {
            let q = "SELECT fingerprint FROM vault_secrets WHERE name = ?1 AND fingerprint <> ''";
            let (fp,) = c.opt::<(String,)>(q, [name])?.ok_or(VaultError::NotFound)?;
            c.execute(
                "INSERT INTO vault_sent (name, fingerprint, sent_ms, note) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (name) DO NOTHING",
                lilith_store::params![name, fp, now_ms(), note],
            )?;
            tag(c, name)?.ok_or(VaultError::NotFound)
        })
    }

    /// The sent tag for `name`, if it was ever sent.
    pub fn sent(&self, name: &str) -> Result<Option<SentTag>> {
        tx::read(&self.store, |c| tag(c, name))
    }
}

fn tag(c: &Conn<'_>, name: &str) -> Result<Option<SentTag>> {
    let q = "SELECT t.sent_ms, t.note, t.fingerprint = s.fingerprint
             FROM vault_sent t JOIN vault_secrets s ON s.name = t.name WHERE t.name = ?1";
    Ok(c.opt::<(i64, String, bool)>(q, [name])?
        .map(|(sent_ms, note, unchanged)| SentTag {
            sent_ms,
            note,
            unchanged,
        }))
}

#[cfg(test)]
mod t {
    use crate::tests::{Fx, VALUE};
    use crate::VaultError;

    #[test]
    fn sent_secret_refuses_rotation_and_clear() {
        let fx = Fx::new();
        let v = fx.vault();
        assert!(matches!(
            v.mark_sent("client/api", ""),
            Err(VaultError::NotFound)
        ));
        v.put("client/api", VALUE.as_bytes()).unwrap();
        let t = v.mark_sent("client/api", "emailed 11-03").unwrap();
        assert!(t.unchanged);
        assert_eq!(
            v.mark_sent("client/api", "again").unwrap().note,
            "emailed 11-03"
        );
        let err = v
            .put("client/api", b"nocturne-rotated-value-0000")
            .unwrap_err();
        assert!(matches!(err, VaultError::SentToClient), "{err}");
        assert!(matches!(
            v.clear("client/api"),
            Err(VaultError::SentToClient)
        ));
        v.put("client/api", VALUE.as_bytes()).unwrap(); // same value: not a rotation
        assert!(v.sent("client/api").unwrap().unwrap().unchanged);
        assert!(v.handle("client/api").is_ok());
        assert_eq!(v.sent("other").unwrap(), None);
    }

    #[test]
    fn unsent_secret_still_rotates() {
        let fx = Fx::new();
        let v = fx.vault();
        v.put("own/key", VALUE.as_bytes()).unwrap();
        v.put("own/key", b"nocturne-rotated-value-0000").unwrap();
        v.clear("own/key").unwrap();
        assert!(matches!(
            v.mark_sent("own/key", ""),
            Err(VaultError::NotFound)
        ));
    }
}
