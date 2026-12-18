//! Certs: one per member and kind; a renewal moves the expiry and logs the old value.

use lilith_store::Ulid;

use crate::config;
use crate::model::{is_day, Cert, Error, Result};
use crate::roster::Roster;

impl Roster {
    /// Add or renew `member`'s cert of `kind` (a configured kind) to end on `expires`.
    pub fn add_cert(&self, member: &str, kind: &str, expires: &str) -> Result<Cert> {
        if !is_day(expires) {
            return Err(Error::Invalid("expires".into()));
        }
        let now = (self.clock)();
        let fresh = Ulid::new().to_string();
        self.store.write(|t| {
            if !config::load(t)?.kinds.iter().any(|k| k.kind == kind) {
                return Ok(Err(Error::Invalid("kind".into())));
            }
            let n: Vec<(String,)> = t.all("SELECT id FROM crew_members WHERE id = ?1", (member,))?;
            if n.is_empty() {
                return Ok(Err(Error::Unknown));
            }
            let old: Vec<(String, String)> = t.all(
                "SELECT id, expires FROM crew_certs WHERE member = ?1 AND kind = ?2",
                (member, kind),
            )?;
            let id = match old.into_iter().next() {
                Some((id, was)) => {
                    t.execute("INSERT INTO crew_cert_log (cert, expires, at_ms) VALUES (?1, ?2, ?3)", (&id, &was, now))?;
                    t.execute("UPDATE crew_certs SET expires = ?2, updated_ms = ?3 WHERE id = ?1", (&id, expires, now))?;
                    id
                }
                None => {
                    t.execute(
                        "INSERT INTO crew_certs (id, member, kind, expires, updated_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
                        (&fresh, member, kind, expires, now),
                    )?;
                    fresh.clone()
                }
            };
            Ok(Ok(Cert { id, kind: kind.into(), expires: expires.into() }))
        })?
    }
}
