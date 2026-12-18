//! SECURITY-REVIEW-1 P9: the book holds a walled `PluginStore`, so a core table read or
//! write through it is refused and rolls back; a filing stages one `tickets.file` event
//! for the host sink, which [`chain_rows`] turns back into the SEC-T11 rows.

use crate::common;

use common::{book_on, new_ticket, recorder, store, walled};
use lilith_plugin_tickets::web::audit::{chain_rows, filing};
use serde_json::{json, Value};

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
            c.execute("UPDATE tickets_tickets SET title = 'x'", ())?;
            c.execute("UPDATE users SET name = 'Mallory'", ())
        })
        .unwrap_err();
    assert!(e.to_string().contains("plugin wall"), "{e}");
    let name = s.read(|c| c.one::<(String,)>("SELECT name FROM users", ()));
    assert_eq!(name.unwrap().0, "Ada", "refused write rolled back");
    let (sink, _seen) = recorder();
    let t = book_on(&s, Some(sink)).create(&new_ticket()).unwrap();
    assert_eq!(t.number, 1, "own tables still work");
}

#[test]
fn a_filing_expands_to_create_then_attach_rows() {
    let b = book_on(&store("wall-rows"), None);
    let t = b.create(&new_ticket()).unwrap();
    let a = b.attachments(&t.id).unwrap();
    assert!(a.is_empty());
    let staged = filing(&t, &a);
    assert_eq!(
        (staged.action.as_str(), staged.actor.as_str()),
        ("tickets.file", "member-ada")
    );
    let rows = chain_rows(&staged);
    assert_eq!(rows.len(), 1);
    let d: Value = serde_json::from_str(&rows[0].data).unwrap();
    assert_eq!(d, json!({ "number": 1, "reporter": "member-ada" }));
    let other = lilith_store::AuditEvent {
        action: "x.y".into(),
        ..staged
    };
    assert_eq!(
        chain_rows(&other),
        vec![other.clone()],
        "others pass through"
    );
}
