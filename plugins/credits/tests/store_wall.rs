//! SECURITY-REVIEW-1 P9: credits holds a walled `PluginStore`, so a core table read or
//! write through it is refused and rolls back; its own tables still work, and audited
//! writes need the host sink.

mod common;

use common::{ada, quiet, rig, walled};
use lilith_store::AuditEvent;

#[test]
fn core_tables_through_the_handle_are_refused() {
    let r = rig(quiet());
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
            c.execute("UPDATE credits_grants SET units = 0", ())?;
            c.execute("UPDATE users SET name = 'Mallory'", ())
        })
        .unwrap_err();
    assert!(e.to_string().contains("plugin wall"), "{e}");
    let name = r
        .store
        .read(|c| c.one::<(String,)>("SELECT name FROM users", ()));
    assert_eq!(name.unwrap().0, "Ada", "refused write rolled back");
    r.credits
        .admin_grant(&ada(), "nocturne-admin", 7, None)
        .unwrap();
    assert_eq!(
        r.credits.balance(&ada()).unwrap(),
        7,
        "own tables still work"
    );
}

#[test]
fn audited_writes_without_a_sink_are_refused() {
    let r = rig(quiet());
    let ev = AuditEvent {
        actor: "nocturne-admin".into(),
        action: "credits.test".into(),
        target: "x".into(),
        data: "{}".into(),
    };
    let e = walled(&r.store)
        .write_audited(|_| Ok(((), Some(ev))))
        .unwrap_err();
    assert!(e.to_string().contains("no audit sink"), "{e}");
}
