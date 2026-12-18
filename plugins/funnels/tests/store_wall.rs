//! The walled `PluginStore`: core tables refused (and rolled back), own tables fine,
//! audited writes need the host sink.

use crate::common::{rig, FakeSeal};
use lilith_plugin_funnels::{Book, Error};
use lilith_store::PluginStore;
use std::sync::Arc;

#[test]
fn core_tables_through_the_handle_are_refused() {
    let r = rig();
    r.store
        .write(|c| {
            c.execute("CREATE TABLE users (id TEXT PRIMARY KEY, name TEXT)", ())?;
            c.execute("INSERT INTO users VALUES ('nocturne-ada', 'Ada')", ())
        })
        .unwrap();
    let h = PluginStore::new(r.store.clone(), "funnels_").unwrap();
    for q in ["SELECT name FROM users", "SELECT name FROM sqlite_master"] {
        let e = h.read(|c| c.all::<(String,)>(q, ())).unwrap_err();
        assert!(e.to_string().contains("plugin wall"), "{e}");
    }
    let e = h
        .write(|c| {
            c.execute("UPDATE funnels_leads SET status = 'lost'", ())?;
            c.execute("UPDATE users SET name = 'Mallory'", ())
        })
        .unwrap_err();
    assert!(e.to_string().contains("plugin wall"), "{e}");
    let name = r
        .store
        .read(|c| c.one::<(String,)>("SELECT name FROM users", ()));
    assert_eq!(name.unwrap().0, "Ada", "refused write rolled back");
    r.launch();
}

#[test]
fn edits_without_an_audit_sink_are_refused() {
    let r = rig();
    let bare = PluginStore::new(r.store.clone(), "funnels_").unwrap();
    let book = Book::new(bare, Arc::new(FakeSeal), Arc::new(|| 0));
    let e = book
        .create_funnel("nocturne-admin", "launch", "Nocturne")
        .unwrap_err();
    assert!(
        matches!(e, Error::Store(_)) && e.to_string().contains("no audit sink"),
        "{e}"
    );
}
