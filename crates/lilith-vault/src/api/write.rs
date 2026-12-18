//! V4: a set/replace/clear and its audit row commit in one write transaction. The row
//! is appended by the host's [`AuditOn`] hook on the vault's write connection (lilithd
//! passes its K1-07 `audit::append_on`); if it fails the whole write rolls back, the
//! secret is unchanged and the caller answers 500.

use std::cell::Cell;

use super::AuditOn;
use crate::{SecretMeta, Vault, VaultError};

/// What a write came to: done, refused by the vault, or rolled back by the audit.
pub(super) enum Wrote {
    Done(SecretMeta),
    Vault(VaultError),
    Audit,
}

fn finish(out: crate::Result<SecretMeta>, audit_failed: bool) -> Wrote {
    match out {
        Ok(m) => Wrote::Done(m),
        Err(_) if audit_failed => Wrote::Audit,
        Err(e) => Wrote::Vault(e),
    }
}

/// Set or replace `name`; the action is decided inside the write (`vault.replace` when
/// a live value was there, else `vault.set`).
pub(super) fn set(v: &Vault, hook: AuditOn, actor: &str, name: &str, value: &[u8]) -> Wrote {
    let failed = Cell::new(false);
    let out = v.put_with(name, value, |c, m, existed| {
        let action = if existed {
            "vault.replace"
        } else {
            "vault.set"
        };
        let data = format!(
            r#"{{"fingerprint":"{}","key_version":{}}}"#,
            super::esc(&m.fingerprint),
            m.key_version
        );
        let out = hook(c, actor, action, &m.name, &data);
        failed.set(out.is_err());
        Ok(out?)
    });
    finish(out, failed.get())
}

/// Clear `name` with its `vault.clear` row in the same write.
pub(super) fn clear(v: &Vault, hook: AuditOn, actor: &str, name: &str) -> Wrote {
    let failed = Cell::new(false);
    let out = v.clear_with(name, |c, m| {
        let data = format!(r#"{{"key_version":{}}}"#, m.key_version);
        let out = hook(c, actor, "vault.clear", &m.name, &data);
        failed.set(out.is_err());
        Ok(out?)
    });
    finish(out, failed.get())
}
