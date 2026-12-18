//! The plugin wall is per connection: host code that runs on another pooled connection
//! while a plugin's walled transaction is open (a vault seal reading plugin state, say)
//! is not walled, while the plugin's own connection still is.

use lilith_store::{PluginStore, Store};

#[test]
fn host_reads_on_another_connection_pass_while_the_plugin_stays_walled() {
    let store = Store::memory("wall-conn").unwrap();
    store
        .write(|c| {
            c.execute("CREATE TABLE core_flags (k TEXT PRIMARY KEY)", ())?;
            c.execute("INSERT INTO core_flags VALUES ('on')", ())?;
            c.execute("CREATE TABLE nocturne_rows (v TEXT)", ())
        })
        .unwrap();
    let walled = PluginStore::new(store.clone(), "nocturne_").unwrap();
    let host = store.clone();
    let seen = walled
        .write(|c| {
            let (k,) = host.read(|h| h.one::<(String,)>("SELECT k FROM core_flags", ()))?;
            c.execute("INSERT INTO nocturne_rows VALUES (?1)", (k.as_str(),))?;
            Ok(k)
        })
        .unwrap();
    assert_eq!(seen, "on", "host connection is not walled");
    let e = walled
        .read(|c| c.one::<(String,)>("SELECT k FROM core_flags", ()))
        .unwrap_err();
    assert!(e.to_string().contains("plugin wall"), "{e}");
    let n = store.read(|c| c.one::<(i64,)>("SELECT COUNT(*) FROM nocturne_rows", ()));
    assert_eq!(n.unwrap().0, 1);
}

/// Review F4: shadow tables are not plain-SQL writable (defensive mode), walled or not.
#[test]
fn fts5_shadow_tables_refuse_direct_writes() {
    let store = Store::memory("wall-shadow").unwrap();
    store
        .write(|c| {
            c.execute("CREATE VIRTUAL TABLE nocturne_fts USING fts5(body)", ())?;
            c.execute("INSERT INTO nocturne_fts (body) VALUES ('lantern')", ())
        })
        .unwrap();
    let walled = PluginStore::new(store.clone(), "nocturne_").unwrap();
    let e = walled
        .write(|c| c.execute("UPDATE nocturne_fts_data SET block = x'00'", ()))
        .unwrap_err();
    assert!(e.to_string().contains("may not be modified"), "{e}");
    let n = walled.read(|c| {
        c.one::<(i64,)>(
            "SELECT count(*) FROM nocturne_fts WHERE nocturne_fts = 'lantern'",
            (),
        )
    });
    assert_eq!(n.unwrap().0, 1, "index still works under the wall");
}
