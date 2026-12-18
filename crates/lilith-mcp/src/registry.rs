//! The tool registry: kernel tools plus plugin tools bound to sdk descriptors.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::checks::{forbidden_cap, write_class};
use crate::tool::{Spec, Tool};

/// Registration refusals. Each names the tool.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RegError {
    #[error("tool {0}: bad name (want [a-z0-9._-], 1 to 64 chars)")]
    BadName(String),
    #[error("tool {0}: registered twice")]
    Duplicate(String),
    #[error("tool {tool}: forbidden capability {cap}")]
    Forbidden { tool: String, cap: String },
    #[error("tool {0}: input schema must be a JSON object without dry_run")]
    BadSchema(String),
    #[error("tool {0}: declared by a plugin manifest but has no handler")]
    Unbound(String),
    #[error("tool {0}: handler not declared by any enabled plugin")]
    Undeclared(String),
    /// A mutating tool on a view scope (SEC-ML M3): writes need an edit/publish class.
    #[error("tool {tool}: mutating tool on read scope {scope}")]
    ReadScope { tool: String, scope: String },
}

/// Every tool this server offers, by name.
#[derive(Default, Clone)]
pub struct Registry {
    tools: BTreeMap<String, Arc<dyn Tool>>,
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.tools.keys()).finish()
    }
}

impl Registry {
    /// The kernel tools only.
    pub fn kernel() -> Result<Self, RegError> {
        let mut r = Self::default();
        for t in crate::kernel::tools() {
            r.add(t)?;
        }
        Ok(r)
    }

    /// Add one tool after checking its spec.
    pub fn add(&mut self, tool: Arc<dyn Tool>) -> Result<(), RegError> {
        let s = tool.spec();
        let ok_char = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '.' | '_' | '-');
        if s.name.is_empty() || s.name.len() > 64 || !s.name.chars().all(ok_char) {
            return Err(RegError::BadName(s.name));
        }
        if let Some(cap) = s.caps.iter().find(|c| forbidden_cap(c)) {
            return Err(RegError::Forbidden {
                tool: s.name.clone(),
                cap: cap.clone(),
            });
        }
        if s.mutating && !write_class(s.scope) {
            let scope = s.scope.perm().to_string();
            return Err(RegError::ReadScope {
                tool: s.name,
                scope,
            });
        }
        let schema_ok = s.input.get("type").and_then(|t| t.as_str()) == Some("object")
            && s.input.pointer("/properties/dry_run").is_none();
        if !schema_ok {
            return Err(RegError::BadSchema(s.name));
        }
        if self.tools.contains_key(&s.name) {
            return Err(RegError::Duplicate(s.name));
        }
        self.tools.insert(s.name, tool);
        Ok(())
    }

    /// Bind plugin handlers to the descriptors of `plugins`' enabled plugins: every
    /// descriptor needs a handler and every handler a descriptor (no tool sneaks in).
    pub fn bind_plugins(
        &mut self,
        plugins: &lilith_sdk::Registry,
        handlers: Vec<Arc<dyn Tool>>,
    ) -> Result<(), RegError> {
        let declared: Vec<String> = plugins.mcp_tools().into_iter().map(|t| t.name).collect();
        self.bind_declared(&declared, handlers)
    }

    /// [`Registry::bind_plugins`] over tool names the host collected itself (the
    /// kernel adapter, which also checks each handler's plugin declared it).
    pub fn bind_declared(
        &mut self,
        declared: &[String],
        handlers: Vec<Arc<dyn Tool>>,
    ) -> Result<(), RegError> {
        let named: Vec<String> = handlers.iter().map(|h| h.spec().name).collect();
        if let Some(n) = named.iter().find(|n| !declared.contains(n)) {
            return Err(RegError::Undeclared(n.clone()));
        }
        if let Some(d) = declared.iter().find(|d| !named.contains(d)) {
            return Err(RegError::Unbound(d.clone()));
        }
        handlers.into_iter().try_for_each(|h| self.add(h))
    }

    /// A per-request copy: tools holding per-call state ([`Tool::fork`]) get a fresh
    /// instance, the rest are shared. Checks are not re-run (SEC-ML M11).
    pub fn fork(&self) -> Self {
        let tools = self.tools.iter();
        let tools = tools.map(|(n, t)| (n.clone(), t.fork().unwrap_or_else(|| t.clone())));
        Self {
            tools: tools.collect(),
        }
    }

    /// Every spec, by name.
    pub fn specs(&self) -> Vec<Spec> {
        self.tools.values().map(|t| t.spec()).collect()
    }

    pub fn get(&self, name: &str) -> Option<&Arc<dyn Tool>> {
        self.tools.get(name)
    }

    pub fn len(&self) -> usize {
        self.tools.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}
