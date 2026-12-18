//! Retention: once the season-end setting has passed, rows last changed before it lose
//! their sealed notes and photos, and profile files uploaded before it go too (ids, names
//! and flags stay; `purged_at` is set).
//! Run by a job or an admin; each purged row writes an access-log change.

use lilith_store::{params, AuditEvent};

use crate::access::{put, Kind};
use crate::model::{Error, Result};
use crate::Household;

const SEASON_END: &str = "season_end_ms";

impl Household {
    /// The season-end instant (ms), if set.
    pub fn season_end(&self) -> Result<Option<i64>> {
        let v = self.db.read(|c| {
            c.opt::<(String,)>(
                "SELECT value FROM household_settings WHERE key = ?1",
                [SEASON_END],
            )
        })?;
        Ok(v.and_then(|(s,)| s.parse().ok()))
    }

    /// Set the season end (admin, audited).
    pub fn set_season_end(&self, actor: &str, ms: i64) -> Result<()> {
        if ms <= 0 {
            return Err(Error::Invalid("season_end_ms"));
        }
        self.db.write_audited(|c| {
            c.execute(
                "INSERT INTO household_settings (key, value) VALUES (?1, ?2) \
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![SEASON_END, ms.to_string()],
            )?;
            let ev = AuditEvent {
                actor: actor.into(),
                action: "household.season_end.set".into(),
                target: SEASON_END.into(),
                data: ms.to_string(),
            };
            Ok(((), Some(ev)))
        })?;
        Ok(())
    }

    /// Purge what the season setting says is due; returns how many rows were cleared.
    pub fn purge(&self, actor: &str) -> Result<usize> {
        let now = self.now();
        let Some(end) = self.season_end()?.filter(|e| *e <= now) else {
            return Ok(0);
        };
        let (n, keys) = self.db.write_audited(|c| {
            let mut keys = Vec::new();
            let mut n = 0usize;
            for table in ["household_dependents", "household_pickups"] {
                let due: Vec<(String, Option<String>)> = c.all(
                    &format!(
                        "SELECT id, photo_key FROM {table} WHERE purged_at IS NULL AND updated < ?1"
                    ),
                    [end],
                )?;
                for (id, key) in due {
                    let sealed = if table == "household_dependents" {
                        ", notes_sealed = NULL, photo_consent_by = NULL, photo_consent_at = NULL"
                    } else {
                        ""
                    };
                    c.execute(
                        &format!(
                            "UPDATE {table} SET photo_key = NULL, purged_at = ?1{sealed} WHERE id = ?2"
                        ),
                        params![now, id],
                    )?;
                    put(c, now, actor, &id, "retention.purge", Kind::Change, "season end")?;
                    keys.extend(key);
                    n += 1;
                }
            }
            let files: Vec<(String, String, Option<String>)> = c.all(
                "SELECT id, subject, object_key FROM household_files \
                 WHERE purged_at IS NULL AND at < ?1",
                [end],
            )?;
            for (id, subject, key) in files {
                c.execute(
                    "UPDATE household_files SET object_key = NULL, purged_at = ?1 WHERE id = ?2",
                    params![now, id],
                )?;
                put(c, now, actor, &subject, "file.purge", Kind::Change, &id)?;
                keys.extend(key);
                n += 1;
            }
            let ev = (n > 0).then(|| AuditEvent {
                actor: actor.into(),
                action: "household.purge".into(),
                target: SEASON_END.into(),
                data: serde_json::json!({ "rows": n, "season_end_ms": end }).to_string(),
            });
            Ok(((n, keys), ev))
        })?;
        self.drop_unused(keys)?;
        Ok(n)
    }
}
