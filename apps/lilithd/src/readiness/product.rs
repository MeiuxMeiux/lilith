//! A product's own readiness rows (the DD-18 to-do gap): `<data>/../site/settings/readiness.toml`
//! ```toml
//! [[checks]]
//! id = "price"            # label, fix (admin link) and `setting` as below
//! label = "Confirm the price"
//! fix = "#/settings"
//! setting = "runs.price_ok"   # green when that plugin's latest settings hold `price_ok = true`
//! [[switches]]
//! key = "booking.enabled"
//! label = "Take bookings"
//! needs = ["price"]
//! ```
//! `setting` is `<plugin>.<path.in.its.settings>`. No file = no rows; a bad file = no rows
//! (logged), so a typo can never turn a guard green. Registered ids win over the file's.

use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use super::{Check, Switch};
use crate::state::AppState;

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    checks: Vec<Row>,
    #[serde(default)]
    switches: Vec<Sw>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    id: String,
    label: String,
    #[serde(default)]
    fix: String,
    setting: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sw {
    key: String,
    label: String,
    needs: Vec<String>,
}

fn read(data: &Path) -> File {
    let Some(p) = data
        .parent()
        .map(|d| d.join("site/settings/readiness.toml"))
    else {
        return File::default();
    };
    let Ok(t) = std::fs::read_to_string(&p) else {
        return File::default();
    };
    toml::from_str(&t).unwrap_or_else(|e| {
        tracing::error!(file = %p.display(), "readiness rows ignored: {e}");
        File::default()
    })
}

/// The product's checks and switches.
pub fn load(data: &Path) -> (Vec<Check>, Vec<Switch>) {
    let f = read(data);
    let checks = f.checks.into_iter().map(|r| {
        let setting = r.setting;
        Check {
            id: r.id,
            label: r.label,
            fix: super::safe_fix(&r.fix),
            run: std::sync::Arc::new(move |st: &AppState| flag(st, &setting)),
        }
    });
    let switches = f.switches.into_iter().map(|s| Switch {
        key: s.key,
        label: s.label,
        needs: s.needs,
    });
    (checks.collect(), switches.collect())
}

/// Green when `<plugin>.<path>` is `true` in that plugin's latest saved settings.
fn flag(st: &AppState, setting: &str) -> super::Verdict {
    let (plugin, path) = setting.split_once('.').ok_or("Not a setting path.")?;
    let q = "SELECT json FROM plugin_settings_revs WHERE plugin = ?1 ORDER BY rev DESC LIMIT 1";
    let row = st
        .store
        .read(|c| c.opt::<(String,)>(q, [plugin]))
        .map_err(|e| e.to_string())?;
    let v: Value = row
        .and_then(|r| serde_json::from_str(&r.0).ok())
        .unwrap_or_default();
    let at = path.split('.').try_fold(&v, |v, k| v.get(k));
    match at {
        Some(Value::Bool(true)) => Ok(()),
        _ => Err(format!(
            "{} is not confirmed yet.",
            setting.replace(['.', '_'], " ")
        )),
    }
}
