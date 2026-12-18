//! Plugin migration wall (SECURITY-REVIEW-1 P7), armed per statement on the runner's
//! connection: CREATE TABLE/INDEX/TRIGGER/VIEW, own FTS5 virtual tables, ALTER, INSERT, UPDATE, SELECT on own
//! `<prefix>*` names in `main` (plus the `sqlite_master` writes that DDL makes); all else
//! refused, except DELETE on an own FTS5 index's shadow tables (`vtab.rs`). Bodies are
//! compiled after the run by `probe.rs` under the runtime [`decide`]. Unarmed, the hook
//! allows everything (kernel and core migrations). The runner's connection is defensive.

use std::sync::{Arc, Mutex};

use rusqlite::hooks::{AuthAction as A, AuthContext, Authorization};
use rusqlite::Connection;

use super::vtab::is_shadow;
use crate::authorizer::{decide, own};

#[derive(Default)]
struct State {
    prefix: Option<String>,
    probe: bool,
    ddl: bool,
    alter: bool,
    sys_write: bool,
    sys_read: bool,
    vtabs: Vec<String>,
    denied: Option<String>,
}

const M: &str = "sqlite_master";
const AUTO: &str = "sqlite_autoindex_";

impl State {
    #[rustfmt::skip]
    fn check(&mut self, ctx: &AuthContext<'_>) -> Result<(), String> {
        let Some(p) = self.prefix.as_deref() else { return Ok(()) };
        if self.probe || ctx.accessor.is_some() {
            return decide(p, ctx);
        }
        let (db, main) = (ctx.database_name, ctx.database_name == Some("main"));
        match ctx.action {
            A::Read { table_name: M, column_name: c } if main => {
                let rowid = c.eq_ignore_ascii_case("rowid");
                (self.sys_write, self.sys_read) = (self.sys_write | rowid, self.sys_read | !rowid);
                Ok(())
            }
            A::Insert { table_name: M } | A::Update { table_name: M, .. } if main => {
                self.sys_write = true;
                Ok(())
            }
            A::Read { table_name: t, .. } | A::Insert { table_name: t } => own(p, t, db),
            A::Update { table_name: t, .. } => own(p, t, db),
            // An own AUTOINCREMENT table makes SQLite create `sqlite_sequence` in the same statement.
            A::CreateTable { table_name: "sqlite_sequence" } if main && self.ddl => Ok(()),
            A::CreateTable { table_name: n } | A::CreateView { view_name: n } => {
                self.ddl = true;
                own(p, n, db)
            }
            // SQLite names a UNIQUE / PRIMARY KEY index `sqlite_autoindex_<table>_<n>`.
            A::Reindex { index_name: n } => own(p, n.strip_prefix(AUTO).unwrap_or(n), db),
            A::CreateIndex { index_name: n, table_name: t }
            | A::CreateTrigger { trigger_name: n, table_name: t } => {
                self.ddl = true;
                own(p, n.strip_prefix(AUTO).unwrap_or(n), db).and(own(p, t, db))
            }
            A::AlterTable { database_name: d, table_name: t } => {
                (self.ddl, self.alter) = (true, true);
                own(p, t, Some(d))
            }
            // An own FTS5 index (its shadow tables `<name>_data` etc. pass the CreateTable arm);
            // module names are case-insensitive in SQLite, so `USING FTS5` is the same (F6).
            A::CreateVtable { table_name: n, module_name: m } if m.eq_ignore_ascii_case("fts5") => {
                self.ddl = true;
                self.vtabs.push(n.to_ascii_lowercase());
                own(p, n, db)
            }
            A::Delete { table_name: t } if is_shadow(&self.vtabs, t) => own(p, t, db),
            A::Delete { table_name } => Err(format!("DELETE FROM {table_name}")),
            A::Select | A::Recursive | A::Function { .. } | A::Pragma { .. } => decide(p, ctx),
            other => Err(format!("{other:?} is not allowed")),
        }
    }

    /// The verdict for the statement just run; clears the per-statement flags.
    fn end(&mut self) -> Option<String> {
        let sys = (self.sys_write && !self.ddl) || (self.sys_read && !self.alter);
        (self.ddl, self.alter, self.sys_write, self.sys_read) = (false, false, false, false);
        let denied = self.denied.take();
        denied.or(sys.then(|| format!("{M} is not an own table")))
    }
}

/// The runner's hook; cheap to clone (shared state).
#[derive(Clone, Default)]
pub(super) struct Wall(Arc<Mutex<State>>);

impl Wall {
    /// Install the (unarmed) hook on the runner's connection.
    pub(super) fn install(&self, c: &mut Connection) -> rusqlite::Result<()> {
        let s = self.0.clone();
        c.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
        c.authorizer(Some(move |ctx: AuthContext<'_>| {
            let Ok(mut st) = s.lock() else {
                return Authorization::Deny;
            };
            match st.check(&ctx) {
                Ok(()) => Authorization::Allow,
                Err(r) => {
                    st.denied.get_or_insert(r);
                    Authorization::Deny
                }
            }
        }))
    }

    /// Arm for `prefix` (`None` disarms); `probe` applies the runtime rule throughout.
    pub(super) fn arm(&self, prefix: Option<&str>, probe: bool) {
        if let Ok(mut s) = self.0.lock() {
            let prefix = prefix.map(str::to_ascii_lowercase);
            *s = State {
                prefix,
                probe,
                ..Default::default()
            };
        }
    }

    /// Own FTS5 indexes that already exist (their shadow tables take DELETE).
    pub(super) fn shadows(&self, vtabs: Vec<String>) {
        if let Ok(mut s) = self.0.lock() {
            s.vtabs = vtabs;
        }
    }

    /// The refusal recorded since the last call, if any.
    pub(super) fn end(&self) -> Option<String> {
        let poisoned = || Some("wall poisoned".to_string());
        self.0.lock().map_or_else(|_| poisoned(), |mut s| s.end())
    }
}
