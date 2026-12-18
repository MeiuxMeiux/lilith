//! SECURITY-REVIEW-1 P9: telemetry holds a walled `PluginStore`, so a core table read or
//! write through it is refused and rolls back; its own tables still work.

use crate::common;

use common::{batch, ev, rows, telemetry, walled, NOCTURNE_A};
use serde_json::json;

#[test]
fn core_tables_through_the_handle_are_refused() {
    let (t, s, _) = telemetry("telemetry-wall");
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
            c.execute("UPDATE telemetry_salts SET salt = NULL", ())?;
            c.execute("UPDATE users SET name = 'Mallory'", ())
        })
        .unwrap_err();
    assert!(e.to_string().contains("plugin wall"), "{e}");
    let name = s.read(|c| c.one::<(String,)>("SELECT name FROM users", ()));
    assert_eq!(name.unwrap().0, "Ada", "refused write rolled back");
    let open = ev(
        "app.opened",
        json!({ "platform": "linux", "channel": "stable" }),
    );
    let r = t.ingest(&batch(NOCTURNE_A, vec![open])).unwrap();
    assert_eq!(r.accepted, 1);
    assert_eq!(rows(&s).len(), 1, "own tables still work");
}
