//! Private profile files (photo, ID, document): JPEG/PNG/WebP/PDF by magic bytes, at most
//! 8 MB, in the private object store (class `household-file`), never public media. A kid
//! photo needs the guardian's photo consent on file. Reading takes two logged steps:
//! [`Household::open_file`] mints a 60 s keyed link, [`Household::read_file`] checks it
//! and logs the read. [`Household::purge_files`] clears files older than the season end.

use lilith_store::{params, FromRow, Row, Ulid};
use serde::Serialize;

use crate::access::{put, Kind};
use crate::model::{Error, Result, MAX_PHOTO};
use crate::photos::is_photo;
use crate::timeline::{known, Profile, Subject};
use crate::Household;

const CLASS: &str = "household-file";
pub const KINDS: &[&str] = &["photo", "id", "doc"];

/// One file as staff lists see it (never the object key).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct File {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub size: i64,
    pub at: i64,
    pub by: String,
}

impl FromRow for File {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        let g = |i| r.get::<_, String>(i);
        Ok(File {
            id: g(0)?,
            name: g(1)?,
            kind: g(2)?,
            size: r.get(3)?,
            at: r.get(4)?,
            by: g(5)?,
        })
    }
}

/// A display name: last path part, no control chars, at most 80 chars.
fn clean(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("");
    let n: String = base.chars().filter(|c| !c.is_control()).take(80).collect();
    if n.trim().is_empty() {
        "file".into()
    } else {
        n.trim().into()
    }
}

impl Household {
    pub fn add_file(
        &self,
        actor: &str,
        s: &Subject,
        kind: &str,
        name: &str,
        b: &[u8],
    ) -> Result<File> {
        if !KINDS.contains(&kind) {
            return Err(Error::Invalid("kind"));
        }
        if b.len() > MAX_PHOTO {
            return Err(Error::TooLarge);
        }
        if !(is_photo(b) || (kind != "photo" && b.starts_with(b"%PDF-"))) {
            return Err(Error::BadType);
        }
        self.db.read(|c| Ok(known(c, s)))??;
        if s.kind == Profile::Kid && kind == "photo" && !self.consented(&s.id)? {
            return Err(Error::ConsentRequired);
        }
        let (key, _) = self
            .objects
            .put_content(CLASS, b)
            .map_err(|e| Error::Objects(e.to_string()))?;
        let f = File {
            id: Ulid::new().to_string(),
            name: clean(name),
            kind: kind.into(),
            size: b.len() as i64,
            at: self.now(),
            by: actor.into(),
        };
        self.db.write(|c| {
            c.execute(
                "INSERT INTO household_files (id, subject_kind, subject, kind, name, size, \
                 object_key, by_user, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    f.id,
                    s.word(),
                    s.id,
                    f.kind,
                    f.name,
                    f.size,
                    key.as_str(),
                    actor,
                    f.at
                ],
            )?;
            put(c, f.at, actor, &s.id, "file.add", Kind::Change, &f.kind)
        })?;
        Ok(f)
    }

    fn consented(&self, kid: &str) -> Result<bool> {
        Ok(self
            .db
            .read(|c| {
                c.opt::<(i64,)>(
                    "SELECT 1 FROM household_dependents WHERE id = ?1 \
                 AND photo_consent_by IS NOT NULL AND purged_at IS NULL",
                    [kid],
                )
            })?
            .is_some())
    }

    /// The profile's live files, newest first.
    pub fn files(&self, s: &Subject) -> Result<Vec<File>> {
        Ok(self.db.read(|c| {
            c.all::<File>(
                "SELECT id, name, kind, size, at, by_user FROM household_files WHERE subject_kind = ?1 \
                 AND subject = ?2 AND purged_at IS NULL ORDER BY at DESC, id DESC LIMIT 200",
                params![s.word(), s.id],
            )
        })?)
    }
}
