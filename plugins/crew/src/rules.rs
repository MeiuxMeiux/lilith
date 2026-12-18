//! The crew rules as one document an owner edits: kids per adult, junior weight, minimum
//! adults, tier names, cert kinds, which kinds are required, and the roles. A change is
//! checked whole (bad rules are refused, nothing written) and each changed key's old value
//! goes to `crew_config_log` with who made it.

use serde::{Deserialize, Serialize};

use crate::config::{self, Kind};
use crate::model::{Error, Result};
use crate::roster::Roster;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    pub ratio: i64,
    pub junior_weight: i64,
    pub min_adults: i64,
    pub tier_adult: String,
    pub tier_junior: String,
    pub kinds: Vec<Kind>,
    pub required: Vec<String>,
    pub roles: Vec<String>,
}

fn bad(what: &str) -> Error {
    Error::Invalid(what.into())
}

/// A slug: 1-32 of a-z, 0-9, `_`, `-`.
fn slug(s: &str) -> bool {
    (1..=32).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// A display name: 1-60 chars after trim, none of the list separators `,` `:`.
fn label(s: &str) -> bool {
    let s = s.trim();
    !s.is_empty() && s.chars().count() <= 60 && !s.contains([',', ':', '\n'])
}

fn unique(v: &[&str]) -> bool {
    let mut s: Vec<&str> = v.to_vec();
    s.sort_unstable();
    s.windows(2).all(|w| w[0] != w[1])
}

impl Rules {
    /// The whole document checked; the error names the first bad field.
    pub fn check(&self) -> Result<()> {
        if !(1..=50).contains(&self.ratio) {
            return Err(bad("ratio"));
        }
        if !(0..=50).contains(&self.junior_weight) {
            return Err(bad("junior_weight"));
        }
        if !(1..=20).contains(&self.min_adults) {
            return Err(bad("min_adults"));
        }
        if !label(&self.tier_adult) || !label(&self.tier_junior) {
            return Err(bad("tiers"));
        }
        let kinds: Vec<&str> = self.kinds.iter().map(|k| k.kind.as_str()).collect();
        if self.kinds.len() > 20
            || !self.kinds.iter().all(|k| slug(&k.kind) && label(&k.label))
            || !unique(&kinds)
        {
            return Err(bad("kinds"));
        }
        let req: Vec<&str> = self.required.iter().map(String::as_str).collect();
        if !unique(&req) || !req.iter().all(|r| kinds.contains(r)) {
            return Err(bad("required"));
        }
        let roles: Vec<&str> = self.roles.iter().map(String::as_str).collect();
        if roles.is_empty() || roles.len() > 20 || !roles.iter().all(|r| slug(r)) || !unique(&roles)
        {
            return Err(bad("roles"));
        }
        Ok(())
    }

    /// The `crew_config` rows this document stores.
    fn rows(&self) -> Vec<(&'static str, String)> {
        let kinds: Vec<String> = self
            .kinds
            .iter()
            .map(|k| format!("{}:{}", k.kind, k.label.trim()))
            .collect();
        vec![
            ("ratio", self.ratio.to_string()),
            ("junior_weight", self.junior_weight.to_string()),
            ("min_adults", self.min_adults.to_string()),
            ("tier_adult", self.tier_adult.trim().into()),
            ("tier_junior", self.tier_junior.trim().into()),
            ("kinds", kinds.join(",")),
            ("required", self.required.join(",")),
            ("roles", self.roles.join(",")),
        ]
    }
}

impl Roster {
    /// The rules as stored now.
    pub fn rules(&self) -> Result<Rules> {
        let c = self.config()?;
        Ok(Rules {
            ratio: c.rule.ratio,
            junior_weight: c.rule.junior_weight,
            min_adults: c.rule.min_adults,
            tier_adult: c.tier_adult,
            tier_junior: c.tier_junior,
            kinds: c.kinds,
            required: c.required,
            roles: c.roles,
        })
    }

    /// Replace the rules with `r` (checked whole first). Unchanged keys are not logged.
    pub fn set_rules(&self, r: &Rules, by: &str) -> Result<Rules> {
        r.check()?;
        let now = (self.clock)();
        self.store.write(|t| {
            let old: Vec<(String, String)> = t.all("SELECT key, value FROM crew_config", [])?;
            for (k, v) in r.rows() {
                let was = old.iter().find(|o| o.0 == k).map(|o| o.1.as_str());
                if was == Some(v.as_str()) {
                    continue;
                }
                t.execute(
                    "INSERT INTO crew_config_log (key, value, by, at_ms) VALUES (?1, ?2, ?3, ?4)",
                    (k, was.unwrap_or(""), by, now),
                )?;
                t.execute(
                    "INSERT INTO crew_config (key, value) VALUES (?1, ?2)
                     ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                    (k, &v),
                )?;
            }
            config::load(t).map(|_| ())
        })?;
        self.rules()
    }
}
