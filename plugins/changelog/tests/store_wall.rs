//! SECURITY-REVIEW-1 P9: the changelog holds a walled `PluginStore`, so a core table
//! read or write through it is refused and rolls back; its own tables still work.

use crate::common;

use common::{store, walled, LOG};
use lilith_plugin_changelog::Changelog;

#[test]
fn core_tables_through_the_handle_are_refused() {
    let s = store("wall-core");
    s.write(|c| {
        c.execute("CREATE TABLE users (id TEXT PRIMARY KEY, name TEXT)", ())?;
        c.execute("INSERT INTO users VALUES ('nocturne-ada', 'Ada')", ())
    })
    .unwrap();
    let h = walled(&s);
    for q in ["SELECT name FROM users", "SELECT name FROM sqlite_master"] {
        let e = h.read(|c| c.all::<(String,)>(q, ())).unwrap_err();
        assert!(e.to_string().contains("plugin wall"), "{e}");
    }
    let e = h
        .write(|c| {
            c.execute("UPDATE changelog_releases SET date = 'x'", ())?;
            c.execute("UPDATE users SET name = 'Mallory'", ())
        })
        .unwrap_err();
    assert!(e.to_string().contains("plugin wall"), "{e}");
    let name = s.read(|c| c.one::<(String,)>("SELECT name FROM users", ()));
    assert_eq!(name.unwrap().0, "Ada", "refused write rolled back");
    let log = Changelog::new(h, std::sync::Arc::new(|| 1));
    assert!(log.regenerate(LOG).is_ok(), "own tables still work");
}
