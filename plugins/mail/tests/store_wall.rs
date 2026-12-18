//! SECURITY-REVIEW-1 P9: mail holds no raw `Store` (lilith-store is a dev-dependency
//! only); every statement runs through the SDK `Ctx`, walled to `mail_`. A core table
//! read or write through it is refused (and leaves the row alone); its own tables work.

use crate::common;

use common::Fx;
use lilith_sdk::caps::CapError;

#[test]
fn core_tables_through_the_ctx_are_refused() {
    let fx = Fx::new();
    fx.store
        .write(|c| {
            c.execute("CREATE TABLE users (id TEXT PRIMARY KEY, name TEXT)", ())?;
            c.execute("INSERT INTO users VALUES ('nocturne-ada', 'Ada')", ())
        })
        .unwrap();
    let ctx = fx.ctx();
    for q in ["SELECT name FROM users", "SELECT name FROM sqlite_master"] {
        let e = ctx.all::<(String,)>(q, &[]).unwrap_err();
        assert!(matches!(e, CapError::Denied { .. }), "{e}");
    }
    let e = ctx
        .execute("UPDATE users SET name = 'Mallory'", &[])
        .unwrap_err();
    assert!(matches!(e, CapError::Denied { .. }), "{e}");
    let name = fx
        .store
        .read(|c| c.one::<(String,)>("SELECT name FROM users", ()));
    assert_eq!(name.unwrap().0, "Ada", "refused write left the row alone");
    let n = ctx
        .execute(
            "INSERT INTO mail_lists (slug, name, created_ms) VALUES ('nocturne', 'Nocturne', 1)",
            &[],
        )
        .unwrap();
    assert_eq!(n, 1, "own tables still work");
}
