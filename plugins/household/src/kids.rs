//! Dependents: add, flags-only lists, sealed notes (write-only for guardians).

use crate::medical::wipe;
use lilith_store::{params, Conn, FromRow, Row, Ulid};

use crate::access::{put, Kind};
use crate::model::{text, Error, Kid, Result, DIETARY, MAX_NAME, MAX_NOTES};
use crate::Household;

/// A new dependent from the guardian portal.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct NewKid {
    pub display_name: String,
    pub birth_year: i64,
    #[serde(default)]
    pub has_allergy: bool,
    #[serde(default)]
    pub dietary: Vec<String>,
}

pub(crate) const KID_COLS: &str = "id, display_name, birth_year, has_allergy, dietary, \
     notes_sealed IS NOT NULL, photo_key IS NOT NULL, photo_consent_by, photo_consent_at";

impl FromRow for Kid {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        let dietary: String = r.get(4)?;
        Ok(Kid {
            id: r.get(0)?,
            display_name: r.get(1)?,
            birth_year: r.get(2)?,
            has_allergy: r.get::<_, i64>(3)? != 0,
            dietary: dietary
                .split(',')
                .filter(|t| !t.is_empty())
                .map(String::from)
                .collect(),
            has_notes: r.get::<_, i64>(5)? != 0,
            has_photo: r.get::<_, i64>(6)? != 0,
            photo_consent_by: r.get(7)?,
            photo_consent_at: r.get(8)?,
        })
    }
}

/// This guardian's kids (flags only), oldest first.
pub(crate) fn kids_of(c: &Conn<'_>, guardian: &str) -> lilith_store::Result<Vec<Kid>> {
    let sql = format!(
        "SELECT {KID_COLS} FROM household_dependents WHERE guardian_user = ?1 ORDER BY created, id"
    );
    c.all::<Kid>(&sql, [guardian])
}

/// Ok when row `id` of `table` belongs to `guardian`; anything else is NotGuardian.
pub(crate) fn owned(c: &Conn<'_>, table: &str, id: &str, guardian: &str) -> Result<()> {
    let sql = format!("SELECT 1 FROM {table} WHERE id = ?1 AND guardian_user = ?2");
    match c.opt::<(i64,)>(&sql, params![id, guardian])? {
        Some(_) => Ok(()),
        None => Err(Error::NotGuardian),
    }
}

/// The sealed plaintext binds the row id, so a blob moved to another row fails to open.
pub(crate) fn bound(id: &str, notes: &str) -> Vec<u8> {
    [id.as_bytes(), b"\0", notes.as_bytes()].concat()
}

impl Household {
    /// Add a dependent for `guardian`; returns its id.
    pub fn add_kid(&self, guardian: &str, k: &NewKid) -> Result<String> {
        let name = text(&k.display_name, MAX_NAME, "display_name")?;
        if !(1900..=2100).contains(&k.birth_year) {
            return Err(Error::Invalid("birth_year"));
        }
        if k.dietary.iter().any(|t| !DIETARY.contains(&t.as_str())) || k.dietary.len() > 16 {
            return Err(Error::Invalid("dietary"));
        }
        let (id, now) = (Ulid::new().to_string(), self.now());
        self.db.write(|c| {
            c.execute(
                "INSERT INTO household_dependents (id, guardian_user, display_name, birth_year, \
                 has_allergy, dietary, created, updated) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                params![
                    id,
                    guardian,
                    name,
                    k.birth_year,
                    k.has_allergy,
                    k.dietary.join(","),
                    now
                ],
            )?;
            put(c, now, guardian, &id, "dependent.add", Kind::Change, "")
        })?;
        Ok(id)
    }

    /// Replace a dependent's sealed notes (empty clears them). Never read back here.
    pub fn set_notes(&self, guardian: &str, id: &str, notes: &str) -> Result<()> {
        let notes = notes.trim();
        if notes.chars().count() > MAX_NOTES {
            return Err(Error::Invalid("notes"));
        }
        let sealed = if notes.is_empty() {
            None
        } else {
            let mut plain = bound(id, notes);
            let s = self.sealer.seal(&plain).map_err(Error::Seal);
            wipe(&mut plain);
            Some(s?)
        };
        let now = self.now();
        self.db.write(|c| {
            if let Err(e) = owned(c, "household_dependents", id, guardian) {
                return Ok(Err(e));
            }
            c.execute(
                "UPDATE household_dependents SET notes_sealed = ?1, updated = ?2 WHERE id = ?3",
                params![sealed, now, id],
            )?;
            put(c, now, guardian, id, "notes.set", Kind::Change, "").map(Ok)
        })?
    }
}
