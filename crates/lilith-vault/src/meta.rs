//! Secret metadata and handles: the only things callers hold. Neither carries bytes.

use std::fmt;

use lilith_store::{FromRow, Row};

/// An opaque reference to one stored secret. Holds no secret bytes; `Debug` shows the
/// name and a redaction; there is no Display, Clone or Serialize.
pub struct SecretHandle {
    id: String,
    name: String,
}

impl fmt::Debug for SecretHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SecretHandle({:?}, <redacted>)", self.name)
    }
}

impl SecretHandle {
    pub(crate) fn new(id: String, name: String) -> Self {
        Self { id, name }
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    /// The secret's name.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// The only readable facts about a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretMeta {
    pub id: String,
    pub name: String,
    pub key_version: u32,
    /// Keyed hash prefix (16 hex chars); stable while the value is unchanged.
    pub fingerprint: String,
    /// Last four characters, or "" for short or non-UTF-8 secrets.
    pub last4: String,
    pub updated_ms: i64,
}

pub(crate) const META_COLS: &str = "id, name, key_version, fingerprint, last4, updated_ms";

impl FromRow for SecretMeta {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            name: r.get(1)?,
            key_version: r.get(2)?,
            fingerprint: r.get(3)?,
            last4: r.get(4)?,
            updated_ms: r.get(5)?,
        })
    }
}

/// Names are 1..=128 of `[A-Za-z0-9._-:/]`.
pub(crate) fn check_name(name: &str) -> crate::Result<()> {
    let ok = |b: u8| b.is_ascii_alphanumeric() || b"._-:/".contains(&b);
    if name.is_empty() || name.len() > crate::MAX_NAME || !name.bytes().all(ok) {
        return Err(crate::VaultError::Invalid(
            "name must be 1..=128 of [A-Za-z0-9._-:/]",
        ));
    }
    Ok(())
}
