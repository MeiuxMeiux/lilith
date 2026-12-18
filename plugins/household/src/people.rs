//! Emergency contacts and authorized pickup persons. Removing a contact or revoking a
//! pickup marks the row (never deleted); a revoked code stops verifying at once.

use lilith_store::{params, Conn, FromRow, Row, Ulid};

use crate::access::{put, Kind};
use crate::code;
use crate::kids::owned;
use crate::model::{phone, text, Contact, Pickup, Result, MAX_NAME, MAX_RELATION};
use crate::Household;

pub(crate) fn contacts_of(c: &Conn<'_>, guardian: &str) -> lilith_store::Result<Vec<Contact>> {
    let rows: Vec<(String, String, String, String)> = c.all(
        "SELECT id, name, phone, relation FROM household_contacts \
         WHERE guardian_user = ?1 AND removed_at IS NULL ORDER BY created, id",
        [guardian],
    )?;
    Ok(rows
        .into_iter()
        .map(|(id, name, phone, relation)| Contact {
            id,
            name,
            phone,
            relation,
        })
        .collect())
}

pub(crate) fn pickups_of(c: &Conn<'_>, guardian: &str) -> lilith_store::Result<Vec<Pickup>> {
    c.all::<Pickup>(
        "SELECT id, name, relation, photo_key IS NOT NULL, active FROM household_pickups \
         WHERE guardian_user = ?1 ORDER BY created, id",
        [guardian],
    )
}

impl FromRow for Pickup {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Pickup {
            id: r.get(0)?,
            name: r.get(1)?,
            relation: r.get(2)?,
            has_photo: r.get::<_, i64>(3)? != 0,
            active: r.get::<_, i64>(4)? != 0,
        })
    }
}

impl Household {
    /// Add an emergency contact; returns its id.
    pub fn add_contact(
        &self,
        guardian: &str,
        name: &str,
        ph: &str,
        relation: &str,
    ) -> Result<String> {
        let (name, ph) = (text(name, MAX_NAME, "name")?, phone(ph)?);
        let relation = text(relation, MAX_RELATION, "relation")?;
        let (id, now) = (Ulid::new().to_string(), self.now());
        self.db.write(|c| {
            c.execute(
                "INSERT INTO household_contacts (id, guardian_user, name, phone, relation, created) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, guardian, name, ph, relation, now],
            )?;
            put(c, now, guardian, &id, "contact.add", Kind::Change, "")
        })?;
        Ok(id)
    }

    /// Remove an emergency contact (marked, kept).
    pub fn remove_contact(&self, guardian: &str, id: &str) -> Result<()> {
        let now = self.now();
        self.db.write(|c| {
            if let Err(e) = owned(c, "household_contacts", id, guardian) {
                return Ok(Err(e));
            }
            c.execute(
                "UPDATE household_contacts SET removed_at = ?1 WHERE id = ?2 AND removed_at IS NULL",
                params![now, id],
            )?;
            put(c, now, guardian, id, "contact.remove", Kind::Change, "").map(Ok)
        })?
    }

    /// Add a pickup person; returns (id, code). The code is never stored or shown again.
    pub fn add_pickup(
        &self,
        guardian: &str,
        name: &str,
        relation: &str,
    ) -> Result<(String, String)> {
        let name = text(name, MAX_NAME, "name")?;
        let relation = text(relation, MAX_RELATION, "relation")?;
        let code = code::fresh()?;
        let hash = self.code_hash(&code)?;
        let (id, now) = (Ulid::new().to_string(), self.now());
        self.db.write(|c| {
            c.execute(
                "INSERT INTO household_pickups (id, guardian_user, name, relation, code_hash, \
                 created, updated) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![id, guardian, name, relation, hash, now],
            )?;
            put(c, now, guardian, &id, "pickup.add", Kind::Change, "")
        })?;
        Ok((id, code))
    }

    /// Revoke a pickup person: their code stops working now.
    pub fn revoke_pickup(&self, guardian: &str, id: &str) -> Result<()> {
        let now = self.now();
        self.db.write(|c| {
            if let Err(e) = owned(c, "household_pickups", id, guardian) {
                return Ok(Err(e));
            }
            c.execute(
                "UPDATE household_pickups SET active = 0, updated = ?1 WHERE id = ?2",
                params![now, id],
            )?;
            put(c, now, guardian, id, "pickup.revoke", Kind::Change, "").map(Ok)
        })?
    }
}
