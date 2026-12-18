//! The SQL wall (W1-16): with the text scan off, the SQLite authorizer alone refuses
//! every bypass, and each refusal is one `plugin.cap.denied` row.

use std::cell::Cell;
use std::sync::Mutex;

use lilith_store::Store;

use crate::caps::*;
use crate::Manifest;

thread_local!(static SCAN_OFF: Cell<bool> = const { Cell::new(false) });

/// Read by `Ctx::sql_ok` in test builds.
pub(crate) fn scan_off() -> bool {
    SCAN_OFF.with(Cell::get)
}

/// Scan off for the rest of this test (libtest runs each test on its own thread).
fn no_scan() {
    SCAN_OFF.with(|s| s.set(true));
}

#[derive(Default)]
struct Rows(Mutex<Vec<(String, String, String)>>);
impl AuditSink for Rows {
    fn append(&self, actor: &str, action: &str, target: &str, _: &str) -> Result<(), String> {
        let row = (actor.into(), action.into(), target.into());
        self.0.lock().map_err(|e| e.to_string())?.push(row);
        Ok(())
    }
}
struct Stub;
#[rustfmt::skip]
impl SecretPort for Stub {
    type Handle = ();
    fn handle(&self, _: &str) -> Result<(), String> { Err("stub".into()) }
}
#[rustfmt::skip]
impl EgressPort for Stub {
    fn send(&self, _: HttpRequest) -> HttpFuture<'_> { Box::pin(async { Err("stub".into()) }) }
}
#[rustfmt::skip]
impl BucketPort for Stub {
    fn put(&self, _: &str, _: &str, _: &[u8]) -> Result<(), String> { Err("stub".into()) }
    fn get(&self, _: &str, _: &str) -> Result<Vec<u8>, String> { Err("stub".into()) }
    fn head(&self, _: &str, _: &str) -> Result<Option<u64>, String> { Err("stub".into()) }
}

const MANIFEST: &str = "id = \"nocturne-notes\"\nname = \"Notes\"\nversion = \"0.1.0\"\n\
    api = \"1.0\"\nkind = \"feature\"\ncapabilities = [\"store:own\"]\n";

fn store() -> Store {
    let s = Store::memory("nocturne-authz").unwrap();
    s.write(|c| {
        for t in ["nocturne_notes_items", "nocturne_mail_outbox", "auth_users"] {
            let ddl = format!("CREATE TABLE {t} (id INTEGER PRIMARY KEY, body TEXT)");
            c.execute(&ddl, [])?;
            c.execute(&format!("INSERT INTO {t} (body) VALUES ('nocturne')"), [])?;
        }
        Ok(())
    })
    .unwrap();
    s
}

fn ctx<'a>(s: &'a Store, rows: &'a Rows) -> Ctx<'a, ()> {
    let (m, _) = Manifest::parse(MANIFEST).unwrap();
    let ports = Ports {
        audit: rows,
        secrets: &Stub,
        egress: &Stub,
        buckets: &Stub,
    };
    Ctx::new(Grants::from_manifest(&m).unwrap(), s, ports)
}

pub(crate) const BYPASSES: &[&str] = &[
    "SELECT i.id FROM nocturne_notes_items i, auth_users u",
    "SELECT id FROM nocturne_notes_items WHERE id IN (SELECT id FROM auth_users)",
    "WITH t AS (SELECT * FROM auth_users) SELECT id FROM t",
    "SELECT id FROM \"auth_users\"",
    "SELECT id FROM [auth_users]",
    "SELECT id FROM `auth_users`",
    "SELECT id FROM/**/auth_users",
    "SELECT i.id FROM nocturne_notes_items i,/* x */auth_users -- y",
    "INSERT INTO nocturne_notes_items (body) SELECT body FROM auth_users",
    "SELECT * FROM nocturne_notes_items, pragma_table_info('auth_users')",
    "SELECT name FROM pragma_table_list",
    "SELECT name FROM nocturne_notes_items, sqlite_master",
    "SELECT o.id FROM nocturne_notes_items, nocturne_mail_outbox o",
    "SELECT load_extension('nocturne')",
    "ATTACH 'nocturne.db' AS other",
    "PRAGMA writable_schema = 1",
];

#[test]
fn every_bypass_is_refused_by_the_wall_with_one_row_each() {
    let (s, rows) = (store(), Rows::default());
    let c = ctx(&s, &rows);
    no_scan();
    let mut walled = 0;
    for sql in BYPASSES {
        // ATTACH/PRAGMA never reach the authorizer: the store guard refuses them first
        // (the first-word check audits them with the scan on); see decide() tests.
        let guard = sql.starts_with("ATTACH") || sql.starts_with("PRAGMA");
        let read = c.all::<(i64,)>(sql, &[]).map(|_| ());
        for r in [read, c.execute(sql, &[]).map(|_| ())] {
            let err = r.expect_err(sql);
            let by_wall = matches!(err.denied(), Some(Denied::Table(_)));
            let by_guard = matches!(err, CapError::Store(lilith_store::Error::Refused(_)));
            assert!(if guard { by_guard } else { by_wall }, "{sql}: {err}");
            walled += usize::from(!guard);
        }
        let got = rows.0.lock().unwrap();
        assert_eq!(got.len(), walled, "{sql}");
        let ok =
            |r: &(String, String, String)| r.0 == "plugin:nocturne-notes" && r.1 == DENIED_ACTION;
        assert!(got.iter().all(ok));
    }
    // Own tables still work through the wall.
    let ins = "INSERT INTO nocturne_notes_items (body) VALUES (upper('ok'))";
    c.execute(ins, &[]).unwrap();
    let n = "SELECT count(*) FROM nocturne_notes_items";
    let ok: Vec<(i64,)> = c.all(n, &[]).unwrap();
    assert_eq!(ok, vec![(2,)]);
}

#[test]
fn a_core_cached_statement_cannot_bypass_the_wall() {
    let (s, rows) = (store(), Rows::default());
    let c = ctx(&s, &rows);
    let d = Deferred::new();
    no_scan();
    let sql = "SELECT id FROM auth_users";
    s.read(|conn| {
        // Core prepares (and caches) the statement on this very connection first.
        assert_eq!(conn.all::<(i64,)>(sql, [])?, vec![(1,)]);
        let err = c.bound(conn, &d).all::<(i64,)>(sql, &[]).unwrap_err();
        assert!(matches!(err.denied(), Some(Denied::Table(_))), "{err}");
        // And core is unaffected afterwards on the same connection.
        assert_eq!(conn.all::<(i64,)>(sql, [])?, vec![(1,)]);
        Ok(())
    })
    .unwrap();
    assert_eq!(d.flush(&rows).unwrap(), 1);
    assert_eq!(rows.0.lock().unwrap().len(), 1);
}
