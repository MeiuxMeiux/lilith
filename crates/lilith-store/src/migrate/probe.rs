//! The second half of the plugin migration wall (SECURITY-REVIEW-1 P7, see `wall.rs`):
//! apply one walled migration, then compile its trigger and view bodies under the wall.

use rusqlite::fallible_iterator::FallibleIterator;
use rusqlite::{params, Batch, Connection};

use super::vtab::{foreign_content, own_vtabs};
use super::wall::Wall;
use super::{Error, Migration};

/// Run `m` armed for `prefix`, then probe the bodies of its own triggers and views.
pub(super) fn apply(hook: &Wall, c: &Connection, m: &Migration, prefix: &str) -> Result<(), Error> {
    let vtabs = own_vtabs(c, prefix)?.into_iter().map(|(n, _)| n).collect();
    hook.arm(Some(prefix), false);
    hook.shadows(vtabs);
    let ran = exec(hook, c, &m.sql).map_err(Error::from);
    hook.arm(None, false);
    let denied = match ran? {
        Some(r) => Some(r),
        None => probe(hook, c, prefix)?,
    };
    denied.map_or(Ok(()), |r| {
        let (plugin, version) = (m.plugin.clone(), m.version);
        Err(Error::Destructive {
            plugin,
            version,
            reason: format!("plugin wall: {r}"),
        })
    })
}

/// Own tables and views: name, is a view, has a trigger, `"c" = "c"` for every column.
const OWN: &str = "SELECT o.name, o.type = 'view', EXISTS (SELECT 1 FROM sqlite_master t
    WHERE t.type = 'trigger' AND t.tbl_name = o.name), (SELECT group_concat(
    printf('\"%w\" = \"%w\"', c.name, c.name), ', ') FROM pragma_table_info(o.name) c)
    FROM sqlite_master o WHERE o.type IN ('table', 'view') AND lower(substr(o.name, 1, ?2)) = ?1";

/// Prepare (never run) a SELECT from each own view and an INSERT, UPDATE (every column)
/// and DELETE on each own table or view with a trigger, under the runtime wall; a
/// table probe that fails to prepare (a broken body) is refused too.
fn probe(hook: &Wall, c: &Connection, prefix: &str) -> Result<Option<String>, Error> {
    for (name, sql) in own_vtabs(c, prefix)? {
        if let Some(r) = foreign_content(prefix, &name, &sql) {
            return Ok(Some(r));
        }
    }
    let p = prefix.to_ascii_lowercase();
    let mut st = c.prepare(OWN)?;
    let row = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?));
    let own: Vec<(String, bool, bool, String)> = st
        .query_map(params![p, p.len() as i64], row)?
        .collect::<Result<_, _>>()?;
    for (name, view, trig, set) in own {
        let n = format!("\"{}\"", name.replace('"', "\"\""));
        let (sel, del) = (format!("SELECT * FROM {n}"), format!("DELETE FROM {n}"));
        let (ins, upd) = (
            format!("INSERT INTO {n} DEFAULT VALUES"),
            format!("UPDATE {n} SET {set}"),
        );
        for (on, sql) in [(view, sel), (trig, ins), (trig, upd), (trig, del)] {
            hook.arm(Some(prefix), true);
            let ok = !on || c.prepare(&sql).is_ok();
            let denied = hook.end();
            hook.arm(None, false);
            match denied {
                Some(r) => return Ok(Some(r)),
                None if !ok && !view => return Ok(Some(format!("{name}: body does not compile"))),
                None => {}
            }
        }
    }
    Ok(None)
}

/// Prepare and run `sql` one statement at a time (arm first); `Ok(Some(reason))` is
/// a refusal, which wins over the error SQLite reports for it.
pub(super) fn exec(hook: &Wall, c: &Connection, sql: &str) -> rusqlite::Result<Option<String>> {
    let mut batch = Batch::new(c, sql);
    loop {
        let step = batch.next().and_then(|st| {
            let Some(mut st) = st else { return Ok(false) };
            let mut rows = st.raw_query();
            while rows.next()?.is_some() {}
            Ok(true)
        });
        if let Some(r) = hook.end() {
            return Ok(Some(r));
        }
        if !step? {
            return Ok(None);
        }
    }
}
