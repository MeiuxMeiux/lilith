//! The guardian's own view ([`Household::me`], flags only), a JSON export of everything
//! held about the household (sealed notes opened for their owner, logged), and delete
//! requests (recorded for staff; nothing is wiped here).

use lilith_store::{params, AuditEvent, Ulid};
use serde_json::{json, Value};

use crate::access::{put, Kind};
use crate::kids::{bound, kids_of};
use crate::medical::wipe;
use crate::model::{Error, Result};
use crate::people::{contacts_of, pickups_of};
use crate::Household;

impl Household {
    /// The guardian portal's household (logged as a view).
    pub fn me(&self, guardian: &str) -> Result<Value> {
        let now = self.now();
        let (kids, contacts, pickups) = self.db.write(|c| {
            put(c, now, guardian, guardian, "household.view", Kind::View, "")?;
            Ok((
                kids_of(c, guardian)?,
                contacts_of(c, guardian)?,
                pickups_of(c, guardian)?,
            ))
        })?;
        let deps: Vec<Value> = kids
            .iter()
            .map(|k| {
                let photo = k.photo_consent_by.as_ref().map(|by| {
                    json!({ "consent_by": by, "consent_at": day(k.photo_consent_at.unwrap_or(0)) })
                });
                json!({ "id": k.id, "display_name": k.display_name, "birth_year": k.birth_year,
                    "has_allergy": k.has_allergy, "dietary": k.dietary, "has_notes": k.has_notes,
                    "photo": if k.has_photo { photo } else { None } })
            })
            .collect();
        Ok(json!({ "dependents": deps, "contacts": contacts,
                    "pickups": pickups.into_iter().filter(|p| p.active).collect::<Vec<_>>() }))
    }

    /// Everything held for `guardian`, as JSON (their own sealed notes included).
    pub fn export(&self, guardian: &str) -> Result<Value> {
        let now = self.now();
        let (kids, contacts, pickups, sealed) = self.db.write(|c| {
            put(
                c,
                now,
                guardian,
                guardian,
                "household.export",
                Kind::View,
                "own export",
            )?;
            let sealed: Vec<(String, Vec<u8>)> = c.all(
                "SELECT id, notes_sealed FROM household_dependents \
                 WHERE guardian_user = ?1 AND notes_sealed IS NOT NULL",
                [guardian],
            )?;
            Ok((
                kids_of(c, guardian)?,
                contacts_of(c, guardian)?,
                pickups_of(c, guardian)?,
                sealed,
            ))
        })?;
        let mut notes = serde_json::Map::new();
        for (id, blob) in sealed {
            let mut plain = self.sealer.open(&blob).map_err(Error::Seal)?;
            let text = plain
                .strip_prefix(bound(&id, "").as_slice())
                .map(|r| String::from_utf8_lossy(r).into_owned());
            wipe(&mut plain);
            notes.insert(
                id,
                json!(text.ok_or(Error::Seal("bound id mismatch".into()))?),
            );
        }
        Ok(
            json!({ "guardian": guardian, "exported_ms": now, "dependents": kids,
                   "notes": notes, "contacts": contacts, "pickups": pickups }),
        )
    }

    /// Record the guardian's request to delete their household data; returns its id.
    pub fn request_delete(&self, guardian: &str) -> Result<String> {
        let (id, now) = (Ulid::new().to_string(), self.now());
        self.db.write_audited(|c| {
            c.execute(
                "INSERT INTO household_delete_requests (id, guardian_user, at) VALUES (?1, ?2, ?3)",
                params![id, guardian, now],
            )?;
            put(
                c,
                now,
                guardian,
                guardian,
                "delete.request",
                Kind::Change,
                "",
            )?;
            let ev = AuditEvent {
                actor: guardian.into(),
                action: "household.delete.request".into(),
                target: id.clone(),
                data: String::new(),
            };
            Ok(((), Some(ev)))
        })?;
        Ok(id)
    }
}

/// `YYYY-MM-DD` (UTC) for a ms instant (civil-from-days, Howard Hinnant).
pub(crate) fn day(ms: i64) -> String {
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}
