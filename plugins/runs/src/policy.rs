//! Cancel policy as admin data (addendum §6): rules + text, versioned in `runs_policies`.
//! Saving makes a new unpublished version; publishing makes it the one new bookings accept
//! (`policy_version` setting) and the one the public sees. Before any publish the public
//! sees nothing. A cancel follows the version the seat was booked under.

use lilith_store::{AuditEvent, Conn};
use serde::Serialize;

use crate::model::{split, Error, Result};
use crate::policy_rules::Rules;
use crate::Runs;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Version {
    pub version: i64,
    pub at: i64,
    pub by: String,
    pub published: bool,
}

/// The admin view: the newest version (published or not) plus the version list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Policy {
    pub rules: Rules,
    pub text: String,
    pub version: i64,
    pub published: bool,
    pub versions: Vec<Version>,
}

fn view(t: &Conn<'_>) -> lilith_store::Result<Policy> {
    let vs: Vec<(i64, i64, String, Option<i64>)> = t.all(
        "SELECT version, at_ms, by_user, published_ms FROM runs_policies ORDER BY version DESC",
        [],
    )?;
    let (rules, text): (String, String) = t.one(
        "SELECT rules, text FROM runs_policies ORDER BY version DESC LIMIT 1",
        [],
    )?;
    let versions: Vec<Version> = vs
        .into_iter()
        .map(|(version, at, by, p)| Version {
            version,
            at,
            by,
            published: p.is_some(),
        })
        .collect();
    Ok(Policy {
        rules: serde_json::from_str(&rules).unwrap_or_default(),
        text,
        version: versions[0].version,
        published: versions[0].published,
        versions,
    })
}

impl Runs {
    pub fn policy(&self) -> Result<Policy> {
        Ok(self.db.read(view)?)
    }

    /// A new unpublished version; the live one is untouched until publish.
    pub fn save_policy(&self, rules: &Rules, text: &str, by: &str) -> Result<Policy> {
        rules.check()?;
        let text = text.trim();
        if text.len() < 20 || text.len() > 4000 {
            return Err(Error::Invalid("policy text 20..4000 chars".into()));
        }
        let (now, j) = (self.now(), serde_json::to_string(rules).unwrap_or_default());
        self.db
            .write(|t| {
                t.execute(
                    "INSERT INTO runs_policies (version, rules, text, by_user, at_ms)
                 SELECT MAX(version) + 1, ?1, ?2, ?3, ?4 FROM runs_policies",
                    (&j, text, by, now),
                )?;
                view(t)
            })
            .map_err(Into::into)
    }

    /// Publish `version`: new bookings accept it and the public sees its text.
    pub fn publish_policy(&self, version: i64, by: &str) -> Result<Policy> {
        let now = self.now();
        self.db.write_audited(|t| {
            let n = t.execute(
                "UPDATE runs_policies SET published_ms = COALESCE(published_ms, ?2) WHERE version = ?1",
                (version, now),
            )?;
            if n == 0 {
                return split(Err(Error::Unknown)).map(|r| (r, None));
            }
            t.execute(
                "INSERT INTO runs_config (key, value) VALUES ('policy_version', ?1)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                [version.to_string()],
            )?;
            let a = AuditEvent {
                actor: by.into(),
                action: "runs.policy_published".into(),
                target: format!("runs_policy:{version}"),
                data: serde_json::json!({ "version": version }).to_string(),
            };
            Ok((view(t).map_err(Error::from), Some(a)))
        })?
    }

    /// (version, text) the public sees: the live version only once published.
    pub fn public_policy(&self) -> Result<Option<(i64, String)>> {
        let q = "SELECT p.version, p.text FROM runs_policies p JOIN runs_config c
                 ON c.key = 'policy_version' AND CAST(c.value AS INTEGER) = p.version
                 WHERE p.published_ms IS NOT NULL";
        Ok(self.db.read(|t| t.opt::<(i64, String)>(q, []))?)
    }

    /// The policy version a seat's guardian accepted at booking.
    pub fn accepted_policy(&self, seat: &str) -> Result<i64> {
        let q = "SELECT policy_version FROM runs_seats WHERE id = ?1";
        let v = self.db.read(|t| t.opt::<(i64,)>(q, [seat]))?;
        v.map(|(v,)| v).ok_or(Error::Unknown)
    }
}
