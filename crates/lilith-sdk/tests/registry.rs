//! Registry: registration checks, each error naming the plugin id.

mod common;

use common::{leak, manifest_with, Guestbook};
use lilith_sdk::{Error, Registry, Warning};

fn register(p: Guestbook) -> Result<Vec<Warning>, Error> {
    Registry::new().register(Box::new(p))
}

#[test]
fn nocturne_registers_disabled() {
    let mut r = Registry::new();
    assert!(r
        .register(Box::new(Guestbook::default()))
        .unwrap()
        .is_empty());
    assert_eq!(r.ids(), vec!["nocturne-guestbook"]);
    assert!(!r.is_enabled("nocturne-guestbook"));
    assert!(r.jobs().is_empty());
    let dup = r.register(Box::new(Guestbook::default())).unwrap_err();
    assert!(matches!(dup, Error::Duplicate(id) if id == "nocturne-guestbook"));
    assert!(matches!(r.enable("nope"), Err(Error::Unknown(_))));
}

#[test]
fn warnings_pass_through_registration() {
    let p = Guestbook {
        manifest: manifest_with("kind = \"feature\"", "kind = \"oracle\""),
        ..Guestbook::default()
    };
    assert!(matches!(
        &register(p).unwrap()[..],
        [Warning::UnknownKind { .. }]
    ));
}

#[test]
fn missing_explicit_capability_names_the_plugin() {
    let p = Guestbook {
        extra_caps: vec!["egress:art".into()],
        ..Guestbook::default()
    };
    let err = register(p).unwrap_err();
    assert!(
        matches!(&err, Error::MissingCapability { plugin, capability }
        if plugin == "nocturne-guestbook" && capability == "egress:art")
    );
    assert!(err.to_string().contains("nocturne-guestbook"), "{err}");
}

#[test]
fn hooks_imply_capabilities() {
    for cap in [
        "\"store:own\", ",
        "\"http:routes\", ",
        "\"jobs\", ",
        "\"events\", ",
    ] {
        let p = Guestbook {
            manifest: manifest_with(cap, ""),
            ..Guestbook::default()
        };
        let err = register(p).unwrap_err();
        let want = cap.trim_matches(|c| c == '"' || c == ',' || c == ' ');
        assert!(
            matches!(&err, Error::MissingCapability { plugin, capability }
            if plugin == "nocturne-guestbook" && capability == want),
            "{err}"
        );
    }
}

#[test]
fn foreign_table_migration_is_refused() {
    let p = Guestbook {
        sql: "CREATE TABLE IF NOT EXISTS users_guestbook (x TEXT)",
        ..Guestbook::default()
    };
    let err = register(p).unwrap_err();
    assert!(
        matches!(&err, Error::Migration { plugin, version: 1, reason }
        if plugin == "nocturne-guestbook" && reason.contains("users_guestbook"))
    );
}

#[test]
fn non_additive_migration_is_refused_by_the_k1_03_linter() {
    // Wipe-shaped SQL is never written in source (scripts/nowipe.sh); the linter's own
    // tests cover those. Here: verbs it bans that pass the ownership check.
    for sql in [
        "VACUUM",
        "PRAGMA nocturne_guestbook_x = 1",
        "ALTER TABLE nocturne_guestbook_entries RENAME TO nocturne_guestbook_old",
    ] {
        let p = Guestbook {
            sql: leak(sql.into()),
            ..Guestbook::default()
        };
        assert!(matches!(register(p), Err(Error::Migration { .. })), "{sql}");
    }
}

#[test]
fn job_kinds_are_namespaced() {
    let p = Guestbook {
        job_kind: "mail.send",
        ..Guestbook::default()
    };
    assert!(
        matches!(register(p), Err(Error::Contribution { plugin, .. })
        if plugin == "nocturne-guestbook")
    );
}
