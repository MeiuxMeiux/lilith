//! SECURITY-REVIEW-1 P9: pricing holds a walled `PluginStore`, so a core table read or
//! write through it is refused and rolls back; its own tables still work, and a put
//! needs the host audit sink (no sink = no revision).

use crate::common;

use common::{doc, rig, walled, NOW};
use lilith_plugin_pricing::{Books, PutError};

#[test]
fn core_tables_through_the_handle_are_refused() {
    let r = rig(5);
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
            c.execute("UPDATE users SET name = 'Mallory'", ())?;
            Ok(())
        })
        .unwrap_err();
    assert!(e.to_string().contains("plugin wall"), "{e}");
    let name = r
        .store
        .read(|c| c.one::<(String,)>("SELECT name FROM users", ()));
    assert_eq!(name.unwrap().0, "Ada", "refused write rolled back");
    r.books
        .put(&doc().to_string(), "nocturne-admin", NOW)
        .unwrap();
    assert_eq!(r.rows(), 1, "own tables still work");
    assert_eq!(r.audit.lock().unwrap().len(), 1, "put audited via the sink");
}

#[test]
fn puts_without_a_sink_are_refused() {
    let r = rig(5);
    let bare = Books::new(walled(&r.store));
    let e = bare.put(&doc().to_string(), "nocturne-admin", NOW);
    let Err(PutError::Store(e)) = e else {
        panic!("put without a sink must fail");
    };
    assert!(e.to_string().contains("no audit sink"), "{e}");
    assert_eq!(r.rows(), 0, "no revision without its audit event");
}
