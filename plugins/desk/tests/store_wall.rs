//! SECURITY-REVIEW-1 P9: the desk holds a walled `PluginStore`, so a core table read or
//! write through it (users, content's own tables, sqlite_master) is refused and rolls
//! back, while desk moves still work and commit their audit row through the host sink.

mod common;

use common::{rig, ED};
use lilith_plugin_desk::Kind;
use lilith_store::PluginStore;

#[test]
fn core_tables_through_the_handle_are_refused() {
    let r = rig("wall_core");
    r.store
        .write(|c| {
            c.execute("CREATE TABLE users (id TEXT PRIMARY KEY, name TEXT)", ())?;
            c.execute("INSERT INTO users VALUES ('nocturne-ada', 'Ada')", ())
        })
        .unwrap();
    let h = PluginStore::new(r.store.clone(), "desk_").unwrap();
    for q in [
        "SELECT name FROM users",
        "SELECT name FROM sqlite_master",
        "SELECT id FROM content_nodes",
    ] {
        let e = h.read(|c| c.all::<(String,)>(q, ())).unwrap_err();
        assert!(e.to_string().contains("plugin wall"), "{e}");
    }
    let e = h
        .write(|c| {
            c.execute("UPDATE desk_stories SET headline = 'x'", ())?;
            c.execute("UPDATE users SET name = 'Mallory'", ())
        })
        .unwrap_err();
    assert!(e.to_string().contains("plugin wall"), "{e}");
    let name = r
        .store
        .read(|c| c.one::<(String,)>("SELECT name FROM users", ()));
    assert_eq!(name.unwrap().0, "Ada", "refused write rolled back");
    let s = r.desk.pitch(ED, Kind::News, "Nocturne night mode").unwrap();
    assert!(!s.id.is_empty(), "own tables still work");
    assert_eq!(r.audited().len(), 1, "audited through the host sink");
}
