//! Profile subjects: a guardian (member id) or a kid (dependent id).

use lilith_store::Conn;

use crate::model::{Error, Result};

/// Whose profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Guardian,
    Kid,
}

/// One profile: a guardian member id or a dependent id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    pub kind: Profile,
    pub id: String,
}

impl Subject {
    pub fn guardian(id: &str) -> Self {
        Self {
            kind: Profile::Guardian,
            id: id.into(),
        }
    }
    pub fn kid(id: &str) -> Self {
        Self {
            kind: Profile::Kid,
            id: id.into(),
        }
    }
    /// From the wire (`guardian` | `kid`, a short id); anything else is Unknown.
    pub fn parse(kind: &str, id: &str) -> Result<Self> {
        let ok = !id.is_empty()
            && id.len() <= 64
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        match (kind, ok) {
            ("guardian", true) => Ok(Self::guardian(id)),
            ("kid", true) => Ok(Self::kid(id)),
            _ => Err(Error::Unknown),
        }
    }
    pub fn word(&self) -> &'static str {
        match self.kind {
            Profile::Guardian => "guardian",
            Profile::Kid => "kid",
        }
    }
}

/// Ok when the subject is on file: a kid row, or a guardian with any household row.
pub(crate) fn known(c: &Conn<'_>, s: &Subject) -> Result<()> {
    let sql = match s.kind {
        Profile::Kid => "SELECT 1 FROM household_dependents WHERE id = ?1",
        Profile::Guardian => {
            "SELECT 1 WHERE EXISTS (SELECT 1 FROM household_dependents WHERE guardian_user = ?1) \
             OR EXISTS (SELECT 1 FROM household_contacts WHERE guardian_user = ?1) \
             OR EXISTS (SELECT 1 FROM household_pickups WHERE guardian_user = ?1)"
        }
    };
    match c.opt::<(i64,)>(sql, [&s.id])? {
        Some(_) => Ok(()),
        None => Err(Error::Unknown),
    }
}
