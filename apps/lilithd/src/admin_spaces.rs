//! Ariadne spaces (W3-05a): the panel catalog grouped into spaces, and one user's view.
//!
//! [`catalog`] is built from the built-in panels plus the manifests and panels of
//! enabled plugins. [`view`] keeps only what `may` allows (a live RBAC check per gated
//! panel); a space with no allowed gated panel is not listed at all (no greyed entries).
//! Panels without a perm (Account) are personal: listed with `space: ""` only for a user
//! who has at least one space. No space = no shell ([`View::None`]).

use serde_json::{json, Value};

/// A merged space: built-in or declared by one or more plugins (first declaration wins).
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceDef {
    pub id: String,
    pub label: String,
    pub icon: Option<String>,
    pub landing: Option<String>,
    pub order: i32,
    pub home_for: Vec<String>,
}

/// Every panel (nav JSON objects with `id`, `space`, optional `perm`) and every space.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub panels: Vec<Value>,
    pub spaces: Vec<SpaceDef>,
}

/// One user's slice of the catalog.
#[derive(Debug, Clone, PartialEq)]
pub enum View {
    /// No space: the shell is refused (403), never rendered empty.
    None,
    Shell(Value),
}

fn def(id: &str, label: &str, order: i32) -> SpaceDef {
    let (id, label) = (id.into(), label.into());
    let (icon, landing, home_for) = (None, None, Vec::new());
    SpaceDef {
        id,
        label,
        icon,
        landing,
        order,
        home_for,
    }
}

/// Built-in spaces: Home first, Settings last.
pub fn builtin_spaces() -> Vec<SpaceDef> {
    vec![def("home", "Home", 0), def("settings", "Settings", 10_000)]
}

/// Merge a plugin's `[[space]]` declarations into `spaces`. A space a panel's plugin
/// declares with a `landing` keeps the first landing; `home_for` roles accumulate.
pub fn merge(
    spaces: &mut Vec<SpaceDef>,
    m: &lilith_sdk::Manifest,
    panel_id: impl Fn(&str) -> String,
) {
    for s in &m.spaces {
        let landing = s.landing.as_deref().map(&panel_id);
        if let Some(have) = spaces.iter_mut().find(|d| d.id == s.id) {
            have.landing = have.landing.take().or(landing);
            have.home_for.extend(s.home_for.iter().cloned());
            continue;
        }
        spaces.push(SpaceDef {
            id: s.id.clone(),
            label: s.label.clone(),
            icon: s.icon.clone(),
            landing,
            order: s.order.unwrap_or(1000),
            home_for: s.home_for.clone(),
        });
    }
}

fn str_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// The user's view: `may(panel)` is asked once per gated panel; `role` picks the role
/// preset landing; `pin` is the user's own re-pinned landing space (if still visible).
pub fn view(
    cat: &Catalog,
    mut may: impl FnMut(&Value) -> bool,
    role: &str,
    pin: Option<&str>,
) -> View {
    let gated: Vec<&Value> = cat
        .panels
        .iter()
        .filter(|p| !str_of(p, "perm").is_empty() && may(p))
        .collect();
    let mut spaces: Vec<&SpaceDef> = cat
        .spaces
        .iter()
        .filter(|s| gated.iter().any(|p| str_of(p, "space") == s.id))
        .collect();
    if spaces.is_empty() {
        return View::None;
    }
    spaces.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.label.cmp(&b.label)));
    let shown = |id: &str| spaces.iter().any(|s| s.id == id);
    let landing = pin
        .filter(|p| shown(p))
        .or_else(|| {
            spaces
                .iter()
                .find(|s| s.home_for.iter().any(|r| r == role))
                .map(|s| s.id.as_str())
        })
        .or_else(|| shown("home").then_some("home"))
        .unwrap_or(spaces[0].id.as_str());
    let list: Vec<Value> = spaces
        .iter()
        .map(|s| {
            let mine = |p: &&&Value| str_of(p, "space") == s.id;
            let first = gated.iter().find(mine).map(|p| str_of(p, "id"));
            let set = s
                .landing
                .as_deref()
                .filter(|l| gated.iter().filter(mine).any(|p| str_of(p, "id") == *l));
            json!({ "id": s.id, "label": s.label, "icon": s.icon, "landing": set.or(first) })
        })
        .collect();
    let mut panels: Vec<Value> = gated.into_iter().cloned().collect();
    for p in cat.panels.iter().filter(|p| str_of(p, "perm").is_empty()) {
        let mut p = p.clone();
        (p["space"], p["personal"]) = (json!(""), json!(true));
        p.as_object_mut().map(|o| o.remove("perm"));
        panels.push(p);
    }
    let rail = list.len() > 1;
    View::Shell(json!({ "spaces": list, "landing": landing, "rail": rail, "panels": panels }))
}
