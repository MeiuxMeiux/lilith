//! Settings (`crew_config`, seeded by the migration): the ratio rule, tier names, cert
//! kinds (`kind:Label,...`), the kinds every adult must hold, and the role names.

use lilith_store::Conn;
use serde::{Deserialize, Serialize};

use crate::ratio::Rule;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kind {
    pub kind: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cfg {
    pub rule: Rule,
    pub tier_adult: String,
    pub tier_junior: String,
    pub kinds: Vec<Kind>,
    pub required: Vec<String>,
    pub roles: Vec<String>,
}

fn list(v: &str) -> Vec<String> {
    v.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

/// The settings, read inside the caller's transaction. A missing or bad number falls back
/// to the seeded default; never a looser rule than the seed.
pub(crate) fn load(t: &Conn<'_>) -> lilith_store::Result<Cfg> {
    let rows: Vec<(String, String)> = t.all("SELECT key, value FROM crew_config", [])?;
    let get = |k: &str| rows.iter().find(|r| r.0 == k).map(|r| r.1.clone());
    let num = |k: &str, d: i64| {
        get(k)
            .and_then(|v| v.trim().parse::<i64>().ok())
            .filter(|n| *n >= 0)
            .unwrap_or(d)
    };
    let kinds = list(&get("kinds").unwrap_or_default())
        .into_iter()
        .map(|p| match p.split_once(':') {
            Some((k, l)) => Kind {
                kind: k.trim().into(),
                label: l.trim().into(),
            },
            None => Kind {
                kind: p.clone(),
                label: p,
            },
        })
        .collect();
    Ok(Cfg {
        rule: Rule {
            ratio: num("ratio", 8),
            junior_weight: num("junior_weight", 0),
            min_adults: num("min_adults", 2),
        },
        tier_adult: get("tier_adult").unwrap_or_else(|| "Adult".into()),
        tier_junior: get("tier_junior").unwrap_or_else(|| "Junior".into()),
        kinds,
        required: list(&get("required").unwrap_or_default()),
        roles: list(&get("roles").unwrap_or_default()),
    })
}
