//! The admin panel catalog (W3-05a): built-ins + enabled plugins' panels, merged spaces.

use super::spaces::{self, Catalog};
use crate::state::AppState;
use serde_json::{json, Value};

const SETTINGS: &str = "settings.edit";
const PLUGINS: &str = "plugins.manage";
const MOD: &str = "community.moderate"; // W4-04e: wire::community::MOD_PERM, feature-free
const DESK: &str = "desk.view"; // W4-09c: plugin perm, inactive (panel hidden) while desk is off
const EDIT: &str = "content.edit"; // W7-04c: wire::pages::EDIT, feature-free
/// Built-ins whose routes belong to a plugin: listed only while that plugin is enabled.
/// DD-25 red: the shell bundles the runs/household/waivers/notify panels but none was listed.
#[rustfmt::skip]
const NEEDS: &[(&str, &str)] = &[
    ("pages", "content"), ("runs", "runs"), ("dayof", "runs"), ("reports", "runs"),
    ("household", "household"), ("waivers", "waivers"), ("notify", "mail"),
];

/// DD-42 live badges on core panels: `plugin:source` (the shell asks that plugin's route).
const BADGES: &[(&str, &str)] = &[("runs", "runs:todo")];

/// Core panels: (id, label, tag, group, perm, space; perm "" = personal, any shell user)
#[rustfmt::skip]
pub const BUILTIN: &[(&str, &str, &str, &str, &str, &str)] = &[
    ("keys", "Keys & budgets", "li-admin-keys", "Settings", SETTINGS, "settings"),
    ("account", "Account", "li-admin-account", "Settings", "", ""),
    ("skins", "Skins", "li-skin-builder", "Appearance", SETTINGS, "settings"),
    ("fonts", "Fonts", "li-admin-fonts", "Appearance", SETTINGS, "settings"),
    ("seasons", "Seasons", "li-admin-seasons", "Appearance", SETTINGS, "settings"),
    ("plugins", "Plugins", "li-admin-plugins", "Settings", PLUGINS, "settings"),
    ("plugin-settings", "Plugin settings", "li-admin-plugin-settings", "Settings", PLUGINS, "settings"),
    ("costs", "Costs", "li-admin-costs", "Settings", SETTINGS, "settings"),
    ("roles", "Roles & activity", "li-admin-roles", "Settings", super::roles::MANAGE, "settings"),
    ("site", "Site", "li-admin-site", "Site", SETTINGS, "settings"),
    ("onboarding", "Get started", "li-admin-onboarding", "Home", SETTINGS, "home"), // DS-64
    ("held", "Held inbox", "li-admin-held", "Moderation", crate::wire::anansi_held::PERM, "home"),
    ("community", "Community", "li-admin-community", "Moderation", MOD, "home"),
    ("desk", "Desk", "li-admin-desk", "Editorial", DESK, "home"),
    ("pages", "Pages", "li-admin-pages", "Editorial", EDIT, "home"),
    // DD-11/13/03/05/09: product panels (NEEDS hides them while their plugin is off). Day of
    // asks runs.manage until the run-scoped roles (runs::roles) are registered perms.
    ("readiness", "Readiness", "li-admin-readiness", "Home", SETTINGS, "home"),
    ("runs", "Trips", "li-admin-runs", "Trips", "runs.manage", "home"),
    ("dayof", "Day of", "li-admin-dayof", "Trips", "runs.manage", "home"),
    ("reports", "Reports", "li-admin-reports", "Trips", "runs.manage", "home"),
    ("household", "Families", "li-admin-household", "People", "household.view", "home"),
    ("waivers", "Waivers", "li-admin-waivers", "People", "waivers.manage", "home"),
    ("notify", "My notifications", "li-admin-notify", "Settings", "", ""),
];

fn panel_tag(plugin: &str, panel: &str) -> String {
    if plugin.rsplit('-').next() == Some(panel) || plugin == panel {
        format!("li-{plugin}")
    } else {
        format!("li-{plugin}-{panel}")
    }
}

/// Every built-in panel and every panel of an enabled plugin, with the merged spaces.
pub fn catalog(st: &AppState) -> Result<Catalog, lilith_kernel::plugins::Error> {
    let mut off = Vec::new();
    for (id, plugin) in NEEDS {
        if !st.plugins.is_enabled(plugin)? {
            off.push(*id);
        }
    }
    let mut panels: Vec<Value> = BUILTIN
        .iter()
        .filter(|b| !off.contains(&b.0))
        .map(|(id, label, tag, group, perm, space)| {
            let mut v = json!({ "id": id, "label": label, "tag": tag, "group": group,
                    "plugin": "", "enabled": true, "perm": perm, "space": space });
            if let Some((_, b)) = BADGES.iter().find(|b| b.0 == *id) {
                v["badge"] = json!(b);
            }
            v
        })
        .collect();
    let mut spaces = spaces::builtin_spaces();
    let mut ids: Vec<String> = BUILTIN.iter().map(|b| b.0.to_string()).collect();
    for p in st.compiled.iter() {
        let m = match lilith_sdk::Manifest::parse(p.manifest()) {
            Ok((m, _)) if st.plugins.is_enabled(&m.id)? => m,
            _ => continue,
        };
        let base = |pn: &str| match m.id.rsplit('-').next() == Some(pn) {
            true => pn.to_string(),
            false => format!("{}-{pn}", m.id),
        };
        let mut nav_id = std::collections::BTreeMap::new();
        for pn in p.panels() {
            let mut id = base(&pn.id);
            if ids.contains(&id) {
                id = format!("{}-{}", m.id, pn.id);
            }
            ids.push(id.clone());
            nav_id.insert(pn.id.clone(), id.clone());
            let entry = m.nav.iter().find(|n| n.id == pn.id);
            let space = entry.map_or(m.spaces.first().map_or("home", |s| &s.id), |n| {
                lilith_sdk::space_of(&m, n)
            });
            let mut v = json!({
                "id": id, "label": pn.title, "tag": panel_tag(&m.id, &pn.id),
                "group": "Plugins", "plugin": m.id, "enabled": true, "space": space,
                "perm": PLUGINS,
            });
            crate::nav_fields::merge_nav(&mut v, entry);
            panels.push(v);
        }
        let link = |l: &str| nav_id.get(l).cloned().unwrap_or_default();
        spaces::merge(&mut spaces, &m, link);
    }
    Ok(Catalog { panels, spaces })
}
