//! `plugin.toml`: the manifest every plugin ships. Unknown fields are refused so typos
//! fail loudly; free-form data goes in the explicit `[extra]` table.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::api::{ApiVersion, Compat, API};
use crate::nav_space::Space;
use crate::{nav::NavEntry, portal::PortalEntry};
use crate::{Error, Warning};

#[path = "manifest_check.rs"]
mod check;
use check::valid_id;
#[path = "manifest_routes.rs"]
mod routes;

/// Kinds this SDK knows. Anything else loads with [`Warning::UnknownKind`].
pub const KNOWN_KINDS: &[&str] = &["feature", "integration", "devtools"];

/// A parsed, validated `plugin.toml`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// `[a-z][a-z0-9-]*`, at most 48 bytes. Also the table prefix (`-` becomes `_`).
    pub id: String,
    pub name: String,
    /// The plugin's own version (free text, non-empty).
    pub version: String,
    /// `"MAJOR.MINOR"`, see [`ApiVersion`].
    pub api: String,
    pub kind: String,
    /// Other plugin ids this one needs (resolved by the kernel registry); <= 64, unique.
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// Egress hosts per capability: `"mail:send" = ["api.mail.example"]`.
    #[serde(default)]
    pub egress: BTreeMap<String, Vec<String>>,
    /// Vault secret names only (`[a-z0-9][a-z0-9_.-]*`, <= 64, unique); never values.
    #[serde(default)]
    pub secrets: Vec<String>,
    /// File name of the settings JSON schema at the plugin crate root (no directories).
    pub settings: Option<String>,
    pub budget: Option<Budget>,
    /// RBAC permissions this plugin adds (A2-10): `<id>.<name>`, see [`Permission`].
    #[serde(default)]
    pub permissions: Vec<Permission>,
    /// Shell menu entries (H14-01), see [`NavEntry`]; optional.
    #[serde(default)]
    pub nav: Vec<NavEntry>,
    /// Work areas this plugin adds or joins (W3-05a), see [`Space`]; optional.
    #[serde(default, rename = "space")]
    pub spaces: Vec<Space>,
    /// Member portal home entries (REL-18), see [`PortalEntry`]; optional.
    #[serde(default)]
    pub portal: Vec<PortalEntry>,
    /// Anonymous routes (BETA-PL-05, manifest_routes.rs); the rest need a session.
    #[serde(default)]
    pub routes: routes::Routes,
    /// Free-form, plugin-owned data; the only place unknown keys are allowed.
    pub extra: Option<toml::Table>,
}

/// Paid plugins declare a budget; the default cap must be 0 (AGENTS.md).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub unit: String,
    pub default_cap: u64,
}

/// One `[[permissions]]` entry: `id = "mail.send"`, `default_roles = ["admin"]`.
/// The id is prefixed by the plugin id (`-` -> `_`); default roles are built-in,
/// never `owner` (owner already holds `*`). The host re-checks both at install.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permission {
    pub id: String,
    #[serde(default)]
    pub default_roles: Vec<String>,
}

impl Manifest {
    /// Parse and validate: newer minor API or unknown kind warn; bad major/id/field errs.
    pub fn parse(text: &str) -> Result<(Self, Vec<Warning>), Error> {
        let m: Manifest = toml::from_str(text).map_err(|e| Error::Manifest(e.to_string()))?;
        let bad = |reason: String| Error::Invalid {
            plugin: m.id.clone(),
            reason,
        };
        if !valid_id(&m.id) {
            return Err(Error::Manifest(format!("bad plugin id {:?}", m.id)));
        }
        if m.name.trim().is_empty() || m.version.trim().is_empty() {
            return Err(bad("name and version must not be empty".into()));
        }
        let found = ApiVersion::parse(&m.api)
            .ok_or_else(|| bad(format!("api {:?} is not \"MAJOR.MINOR\"", m.api)))?;
        let mut warnings = Vec::new();
        match found.compat(API) {
            Compat::Ok => {}
            Compat::NewerMinor => warnings.push(Warning::NewerMinor {
                plugin: m.id.clone(),
                found,
                host: API,
            }),
            Compat::Incompatible => {
                return Err(Error::Api {
                    plugin: m.id.clone(),
                    found,
                    host: API,
                })
            }
        }
        if !KNOWN_KINDS.contains(&m.kind.as_str()) {
            warnings.push(Warning::UnknownKind {
                plugin: m.id.clone(),
                kind: m.kind.clone(),
            });
        }
        if let Some(cap) = m.egress.keys().find(|c| !m.capabilities.contains(c)) {
            return Err(bad(format!("egress for undeclared capability {cap}")));
        }
        if let Some(b) = &m.budget {
            if b.default_cap != 0 {
                return Err(bad("budget.default_cap must be 0".into()));
            }
        }
        check::fields(&m).map_err(bad)?;
        m.routes.check().map_err(bad)?;
        crate::validate::permissions(&m).map_err(bad)?;
        crate::nav::check(&m)
            .and_then(|_| crate::portal::check(&m))
            .map_err(bad)?;
        Ok((m, warnings))
    }

    /// The plugin id rule (shape and reserved core prefixes), for tools like `lilith plugin new`.
    pub fn valid_id(id: &str) -> bool {
        valid_id(id)
    }

    /// The parsed API version (validated by [`Manifest::parse`]).
    pub fn api_version(&self) -> Option<ApiVersion> {
        ApiVersion::parse(&self.api)
    }
}
