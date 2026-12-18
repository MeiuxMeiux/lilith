//! [`Ctx`]: the only handle a plugin gets. Fields are private; every method checks the
//! grant first and audits a denial before returning it.

use lilith_store::authorizer::WallError;
use lilith_store::{FromRow, Store, ToSql};

use crate::caps::bound::{Db, Deferred};
use crate::caps::bucket::Bucket;
use crate::caps::grants::host_of;
use crate::caps::DENIED_ACTION;
use crate::caps::{json_str, CapError, Denied, Grants, HttpRequest, HttpResponse, Ports};
use crate::caps::{Intent, Intents};
use crate::owned;

/// First words a runtime statement may start with (schema changes are migrations).
const STATEMENTS: &[&str] = &["SELECT", "INSERT", "UPDATE", "DELETE", "REPLACE", "WITH"];

/// A plugin's capability-limited context.
pub struct Ctx<'a, H> {
    pub(super) grants: Grants,
    pub(super) db: Db<'a>,
    pub(super) ports: Ports<'a, H>,
    pub(super) dry: Option<&'a Intents>,
}

impl<'a, H> Ctx<'a, H> {
    pub fn new(grants: Grants, store: &'a Store, ports: Ports<'a, H>) -> Self {
        #[rustfmt::skip]
        return Self { grants, db: Db::Store(store), ports, dry: None };
    }

    pub fn plugin(&self) -> &str {
        &self.grants.plugin
    }

    /// Run one write statement against the plugin's own tables.
    pub fn execute(&self, sql: &str, params: &[&dyn ToSql]) -> Result<usize, CapError> {
        self.sql_ok(sql)?;
        let p = &self.grants.prefix;
        let r = match &self.db {
            Db::Store(s) => s.write(|c| Ok(c.walled(p, |c| c.execute(sql, params))))?,
            Db::Tx(c, _) => c.walled(p, |c| c.execute(sql, params)),
        };
        self.walled(r)
    }

    /// All rows of one read statement against the plugin's own tables.
    pub fn all<T: FromRow>(&self, sql: &str, params: &[&dyn ToSql]) -> Result<Vec<T>, CapError> {
        self.sql_ok(sql)?;
        let p = &self.grants.prefix;
        let r = match &self.db {
            Db::Store(s) => s.read(|c| Ok(c.walled(p, |c| c.all(sql, params))))?,
            Db::Tx(c, _) => c.walled(p, |c| c.all(sql, params)),
        };
        self.walled(r)
    }

    /// Opaque handle to a declared secret; never plaintext.
    pub fn secret(&self, name: &str) -> Result<H, CapError> {
        if !self.grants.secrets.contains(name) {
            return Err(self.deny(Denied::Secret(name.to_string())));
        }
        self.ports.secrets.handle(name).map_err(CapError::Backend)
    }

    /// Send through egress when the capability is declared and the host listed for it.
    pub async fn http(&self, req: HttpRequest) -> Result<HttpResponse, CapError> {
        let (capability, host) = (req.capability.clone(), req.url.clone());
        let host = host_of(&req.url).ok_or_else(|| self.deny(Denied::Host { capability, host }))?;
        self.grants
            .host(&req.capability, &host)
            .map_err(|d| self.deny(d))?;
        self.dry_gate(|| Intent::http(&req.capability, &req.method, &req.url))?;
        self.ports.egress.send(req).await.map_err(CapError::Backend)
    }

    /// A declared bucket (`storage:<name>`).
    pub fn bucket(&self, name: &str) -> Result<Bucket<'_, 'a, H>, CapError> {
        if !self.grants.buckets.contains(name) {
            return Err(self.deny(Denied::Bucket(name.to_string())));
        }
        Ok(Bucket {
            ctx: self,
            name: name.to_string(),
        })
    }

    /// The authorizer is the wall: its refusals are audited table denials.
    fn walled<T>(&self, r: Result<T, WallError>) -> Result<T, CapError> {
        r.map_err(|e| match e {
            WallError::Denied(r) => self.deny(Denied::Table(r)),
            WallError::Store(e) => e.into(),
        })
    }

    /// The text scan: a friendly early error; [`Self::walled`] is the wall.
    fn sql_ok(&self, sql: &str) -> Result<(), CapError> {
        #[cfg(test)]
        if crate::caps::tests_authz::scan_off() {
            return Ok(());
        }
        let first = sql
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .find(|w| !w.is_empty())
            .unwrap_or("")
            .to_ascii_uppercase();
        if !STATEMENTS.contains(&first.as_str()) {
            return Err(self.deny(Denied::Statement(first)));
        }
        owned::check(sql, &self.grants.prefix).map_err(|r| self.deny(Denied::Table(r)))
    }

    /// Write the audit row (tx-bound: queue it on the [`Deferred`]), then hand back the
    /// typed denial.
    pub(super) fn deny(&self, denied: Denied) -> CapError {
        let plugin = self.grants.plugin.clone();
        let (kind, target) = denied.kind_target();
        let data = format!(
            "{{\"kind\":{},\"reason\":{}}}",
            json_str(kind),
            json_str(&denied.to_string())
        );
        let actor = format!("plugin:{plugin}");
        let target = format!("{kind}:{target}");
        let res = match &self.db {
            Db::Tx(_, d) => Deferred::push(d, &actor, &target, &data),
            Db::Store(_) => self
                .ports
                .audit
                .append(&actor, DENIED_ACTION, &target, &data),
        };
        match res {
            Ok(()) => CapError::Denied { plugin, denied },
            Err(audit) => CapError::Unaudited {
                plugin,
                denied,
                audit,
            },
        }
    }
}

impl<H> std::fmt::Debug for Ctx<'_, H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ctx")
            .field("grants", &self.grants)
            .finish_non_exhaustive()
    }
}
