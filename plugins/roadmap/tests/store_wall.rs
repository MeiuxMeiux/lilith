//! SECURITY-REVIEW-1 P9: the roadmap board holds a walled `PluginStore`, so a core table
//! read or write through it is refused and rolls back; its own tables still work.

use crate::common;

use std::sync::Arc;

use common::{nocturne, store, walled, MEMBERS};
use lilith_plugin_roadmap::Board;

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
            c.execute("UPDATE roadmap_items SET title = 'x'", ())?;
            c.execute("UPDATE users SET name = 'Mallory'", ())
        })
        .unwrap_err();
    assert!(e.to_string().contains("plugin wall"), "{e}");
    let name = s.read(|c| c.one::<(String,)>("SELECT name FROM users", ()));
    assert_eq!(name.unwrap().0, "Ada", "refused write rolled back");
    let b = Board::new(h, Arc::new(|| 1), Arc::new(|m: &str| MEMBERS.contains(&m)));
    assert_eq!(
        b.sync_cards(&nocturne()).unwrap(),
        3,
        "own tables still work"
    );
}
