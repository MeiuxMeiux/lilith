//! SECURITY-REVIEW-1 P9: sms holds a walled `PluginStore`, so a core table read or write
//! through it is refused and rolls back; its own tables still work, and an admin change
//! with no host audit sink installed is refused rather than committed unaudited.

use crate::common;

use common::{rig, TO};
use lilith_plugin_sms::State;
use lilith_store::AuditEvent;

#[test]
fn core_tables_through_the_handle_are_refused() {
    let r = rig();
    r.store
        .write(|c| {
            c.execute("CREATE TABLE users (id TEXT PRIMARY KEY, name TEXT)", ())?;
            c.execute("INSERT INTO users VALUES ('nocturne-ada', 'Ada')", ())
        })
        .unwrap();
    let h = r.walled();
    for q in [
        "SELECT name FROM users",
        "SELECT name FROM sqlite_master",
        "SELECT scope FROM ledger_caps",
    ] {
        let e = h.read(|c| c.all::<(String,)>(q, ())).unwrap_err();
        assert!(e.to_string().contains("plugin wall"), "{q}: {e}");
    }
    let e = h
        .write(|c| {
            c.one::<(i64,)>("SELECT COUNT(*) FROM sms_setup_steps", ())?;
            c.execute("UPDATE users SET name = 'Mallory'", ())
        })
        .unwrap_err();
    assert!(e.to_string().contains("plugin wall"), "{e}");
    let name = r
        .store
        .read(|c| c.one::<(String,)>("SELECT name FROM users", ()));
    assert_eq!(name.unwrap().0, "Ada", "refused write rolled back");
    let s = r.ready();
    assert_eq!(s.state().unwrap(), State::Ok, "own tables still work");
    assert!(!s.is_opted_out(TO).unwrap());
}

#[test]
fn an_audited_change_without_a_sink_is_refused() {
    let r = rig();
    let ev = AuditEvent {
        actor: "nocturne-ada".into(),
        action: "sms.state".into(),
        target: "sms".into(),
        data: "fixture".into(),
    };
    let e = r
        .walled()
        .write_audited(|c| {
            c.one::<(i64,)>("SELECT COUNT(*) FROM sms_setup_steps", ())?;
            Ok(((), Some(ev)))
        })
        .unwrap_err();
    assert!(e.to_string().contains("no audit sink"), "{e}");
}
