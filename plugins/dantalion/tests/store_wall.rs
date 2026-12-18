//! SECURITY-REVIEW-1 P9: Dantalion holds a walled `PluginStore`, so a core table read or
//! write through it is refused and rolls back; its own tables (FTS5 too) still work.

mod common;

use common::{corpus, pace, rig, walled, Mem, T0};

#[test]
fn core_tables_through_the_handle_are_refused() {
    let r = rig();
    r.store
        .write(|c| {
            c.execute("CREATE TABLE users (id TEXT PRIMARY KEY, name TEXT)", ())?;
            c.execute("INSERT INTO users VALUES ('nocturne-ada', 'Ada')", ())
        })
        .unwrap();
    let h = walled(&r.store);
    for q in ["SELECT name FROM users", "SELECT name FROM sqlite_master"] {
        let e = h.read(|c| c.all::<(String,)>(q, ())).unwrap_err();
        assert!(e.to_string().contains("plugin wall"), "{e}");
    }
    let e = h
        .write(|c| {
            c.execute("UPDATE dantalion_watches SET reason = 'x'", ())?;
            c.execute("UPDATE users SET name = 'Mallory'", ())
        })
        .unwrap_err();
    assert!(e.to_string().contains("plugin wall"), "{e}");
    let name = r
        .store
        .read(|c| c.one::<(String,)>("SELECT name FROM users", ()));
    assert_eq!(name.unwrap().0, "Ada", "refused write rolled back");
    let e = h
        .read(|c| c.all::<(i64,)>("PRAGMA user_version", ()))
        .unwrap_err();
    assert!(
        e.to_string().contains("PRAGMA") || e.to_string().contains("refused"),
        "{e}"
    );

    r.watches().add("nocturne", T0, "mem", "").unwrap();
    r.worker(pace(), Mem::new("mem", corpus("nocturne")))
        .run(100)
        .unwrap();
    let hits = r
        .archive
        .search(&lilith_search::Expr::parse("lantern").unwrap(), None, 50);
    assert_eq!(
        hits.unwrap().len(),
        10,
        "own tables and the FTS5 index still work"
    );
}
