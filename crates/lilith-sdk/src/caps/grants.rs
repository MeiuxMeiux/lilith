//! [`Grants`]: what one plugin may touch, derived from its manifest.

use std::collections::{BTreeMap, BTreeSet};

use crate::caps::Denied;
use crate::Manifest;

/// Capability name prefixes no plugin may hold (secret plaintext, passkeys, budgets).
pub const FORBIDDEN: &[&str] = &[
    "vault:", "secrets:", "secret:", "passkey", "auth:", "budget:", "ledger:",
];

/// The resolved grants of one plugin. Built once; read-only afterwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grants {
    pub(crate) plugin: String,
    pub(crate) prefix: String,
    pub(crate) capabilities: BTreeSet<String>,
    /// capability -> allowed hosts (lowercase).
    pub(crate) hosts: BTreeMap<String, BTreeSet<String>>,
    pub(crate) secrets: BTreeSet<String>,
    pub(crate) buckets: BTreeSet<String>,
}

impl Grants {
    /// Resolve a validated manifest. Refuses any [`FORBIDDEN`] capability.
    pub fn from_manifest(m: &Manifest) -> Result<Self, Denied> {
        if let Some(c) = m.capabilities.iter().find(|c| forbidden(c)) {
            return Err(Denied::Forbidden(c.clone()));
        }
        let mut hosts: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (cap, list) in &m.egress {
            let set = hosts.entry(cap.clone()).or_default();
            set.extend(list.iter().map(|h| h.to_ascii_lowercase()));
        }
        for c in &m.capabilities {
            if let Some(h) = c.strip_prefix("egress:") {
                hosts
                    .entry(c.clone())
                    .or_default()
                    .insert(h.to_ascii_lowercase());
            }
        }
        let buckets = m
            .capabilities
            .iter()
            .filter_map(|c| c.strip_prefix("storage:"))
            .map(str::to_string)
            .collect();
        Ok(Self {
            plugin: m.id.clone(),
            prefix: m.table_prefix(),
            capabilities: m.capabilities.iter().cloned().collect(),
            hosts,
            secrets: m.secrets.iter().cloned().collect(),
            buckets,
        })
    }

    pub fn plugin(&self) -> &str {
        &self.plugin
    }

    /// `Ok` when `host` is listed for the declared `capability`.
    #[cfg(feature = "store")]
    pub(crate) fn host(&self, capability: &str, host: &str) -> Result<(), Denied> {
        if !self.capabilities.contains(capability) {
            return Err(Denied::Capability(capability.to_string()));
        }
        let ok = self
            .hosts
            .get(capability)
            .is_some_and(|s| s.contains(&host.to_ascii_lowercase()));
        if ok {
            Ok(())
        } else {
            Err(Denied::Host {
                capability: capability.to_string(),
                host: host.to_string(),
            })
        }
    }
}

fn forbidden(cap: &str) -> bool {
    let c = cap.to_ascii_lowercase();
    FORBIDDEN.iter().any(|f| c.starts_with(f))
}

/// Lowercase host of an `http(s)` URL; `None` when it does not parse.
#[cfg(feature = "store")]
pub(crate) fn host_of(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    matches!(u.scheme(), "http" | "https").then_some(())?;
    u.host_str().map(str::to_ascii_lowercase)
}
