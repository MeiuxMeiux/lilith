//! HEARTH-04 starters: six manifests (`templates/starters/<id>.toml`: name, note, plugins in
//! enable order, an optional skin, seed pages in the fixture shape), embedded at build time.
//! Applying one is additive ([`apply`]): plugins already on stay on, nothing is switched
//! off, pages merge through the content import (new nodes added, existing ones never
//! changed), and the skin is set only while no admin has saved one.
//! - GET  /admin/api/starters      -> `{starters:[{id,name,note,plugins,skin,available,missing}]}`
//! - POST /admin/api/starters/{id} -> 200 [`apply::Applied`]; plugins.manage + step-up + CSRF
//!   (it enables plugins, which is an install); 404 unknown; 409 `unavailable` when this
//!   build lacks one of its plugins (nothing changed).

pub mod apply;
mod routes;

pub use routes::{routes, ROUTES};

use serde::Deserialize;

/// `(id, manifest text)` in the wizard's order.
const FILES: [(&str, &str); 6] = [
    (
        "website",
        include_str!("../../../../templates/starters/website.toml"),
    ),
    (
        "signups",
        include_str!("../../../../templates/starters/signups.toml"),
    ),
    (
        "shop",
        include_str!("../../../../templates/starters/shop.toml"),
    ),
    (
        "community",
        include_str!("../../../../templates/starters/community.toml"),
    ),
    (
        "bookings",
        include_str!("../../../../templates/starters/bookings.toml"),
    ),
    (
        "blank",
        include_str!("../../../../templates/starters/blank.toml"),
    ),
];

/// One starter manifest.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Starter {
    #[serde(skip)]
    pub id: String,
    pub name: String,
    pub note: String,
    /// Enable order: a plugin's dependencies come before it.
    pub plugins: Vec<String>,
    #[serde(default)]
    pub skin: Option<String>,
    /// Fixture pages (`slug`, `title`, `summary`, `[[blocks]]`), see content's fixture converter.
    #[serde(default)]
    pub pages: Vec<toml::Table>,
}

fn parse(id: &str, text: &str) -> Result<Starter, String> {
    let mut s: Starter = toml::from_str(text).map_err(|e| format!("starter {id}: {e}"))?;
    s.id = id.to_string();
    Ok(s)
}

/// Every starter, in order. A manifest that fails to parse is a build bug (tests parse all).
pub fn all() -> Result<Vec<Starter>, String> {
    FILES.iter().map(|(id, t)| parse(id, t)).collect()
}

/// The starter called `id`, if any.
pub fn get(id: &str) -> Result<Option<Starter>, String> {
    let Some((id, t)) = FILES.iter().find(|f| f.0 == id) else {
        return Ok(None);
    };
    parse(id, t).map(Some)
}

impl Starter {
    /// Plugins this build does not carry (`known` = the registry has it).
    pub fn missing(&self, known: impl Fn(&str) -> bool) -> Vec<String> {
        self.plugins.iter().filter(|p| !known(p)).cloned().collect()
    }
}
