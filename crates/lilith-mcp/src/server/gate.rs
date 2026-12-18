//! Token gate (SEC-ML M11): each scope is verified at most once per request (a verify
//! that passes stamps `last_used_ms`), and the transport's authentication check uses
//! the scope the request will need, so a `tools/call` costs one verify write.

use lilith_auth::agent::{self, Principal, Scope};
use serde_json::Value;

use super::Server;
use crate::rpc;

/// How the token fared for one scope.
#[derive(Clone)]
pub(super) enum Gate {
    Pass(Principal),
    Hidden,
    Refused(String),
}

impl Server {
    /// True when the presented token is genuine, live and unexpired, whatever its
    /// scopes (transports answer 401 otherwise). `Err` only for a store failure.
    pub fn authenticated(&self) -> Result<bool, String> {
        self.authenticated_as(Scope::ALL[0])
    }

    /// [`Server::authenticated`], checked for the scope `line` will need (the called
    /// tool's), so the later call reuses this verify instead of writing again.
    pub fn authenticated_for(&self, line: &str) -> Result<bool, String> {
        let scope = rpc::parse(line)
            .ok()
            .filter(|r| r.method == "tools/call")
            .and_then(|r| match r.params.get("name") {
                Some(Value::String(n)) => self.reg.get(n).map(|t| t.spec().scope),
                _ => None,
            });
        self.authenticated_as(scope.unwrap_or(Scope::ALL[0]))
    }

    fn authenticated_as(&self, scope: Scope) -> Result<bool, String> {
        match self.gate(scope) {
            Ok(Gate::Pass(_) | Gate::Hidden) => Ok(true),
            Ok(Gate::Refused(_)) => Ok(false),
            Err((_, m)) => Err(m),
        }
    }

    /// Verify the token live for `scope`, once per request per scope.
    pub(super) fn gate(&self, scope: Scope) -> Result<Gate, (i64, String)> {
        use agent::Error as E;
        let mut memo = self.gates.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(g) = memo.get(&scope) {
            return Ok(g.clone());
        }
        let g = match self
            .agents
            .verify(&self.store, self.hook.as_ref(), &self.token, scope)
        {
            Ok(p) => Gate::Pass(p),
            Err(E::NotGranted(_) | E::Forbidden(_)) => Gate::Hidden,
            Err(E::Store(e)) => return Err((rpc::INTERNAL, format!("store: {e}"))),
            Err(e) => Gate::Refused(e.to_string()),
        };
        memo.insert(scope, g.clone());
        Ok(g)
    }
}
