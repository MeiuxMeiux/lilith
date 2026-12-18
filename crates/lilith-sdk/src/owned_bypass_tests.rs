//! Bypass corpus (W1-16) against the text scan. The scan is the friendly early error,
//! not the wall: the misses below are refused by the SQLite authorizer
//! (`caps::tests_authz`, which runs the same corpus with the scan off).

use super::check;
use crate::caps::tests_authz::BYPASSES;
use lilith_store::authorizer::decide;
use rusqlite::hooks::{AuthAction, AuthContext, TransactionOperation};

const P: &str = "nocturne_notes_";

/// Known scan misses: names after a comma in a FROM list, and bare function calls.
const SCAN_MISSES: &[&str] = &[
    "SELECT i.id FROM nocturne_notes_items i, auth_users u",
    "SELECT i.id FROM nocturne_notes_items i,/* x */auth_users -- y",
    "SELECT * FROM nocturne_notes_items, pragma_table_info('auth_users')",
    "SELECT name FROM nocturne_notes_items, sqlite_master",
    "SELECT o.id FROM nocturne_notes_items, nocturne_mail_outbox o",
    "SELECT load_extension('nocturne')",
    // Statement kinds are refused by Ctx's first-word check and the store guard.
    "ATTACH 'nocturne.db' AS other",
    "PRAGMA writable_schema = 1",
];

#[test]
fn scan_refuses_every_bypass_except_the_known_misses() {
    for &sql in BYPASSES {
        let refused = check(sql, P).is_err();
        assert_eq!(refused, !SCAN_MISSES.contains(&sql), "{sql}");
    }
}

#[test]
fn every_known_miss_is_in_the_wall_corpus() {
    for &sql in SCAN_MISSES {
        assert!(BYPASSES.contains(&sql), "{sql}");
    }
}

/// The wall itself (statements the store guard stops before the authorizer sees them).
#[test]
fn decide_refuses_attach_pragma_and_foreign_schemas() {
    let at = |action, db| AuthContext {
        action,
        database_name: db,
        accessor: None,
    };
    let no = [
        at(AuthAction::Attach { filename: "x.db" }, None),
        at(
            AuthAction::Pragma {
                pragma_name: "user_version",
                pragma_value: None,
            },
            None,
        ),
        at(
            AuthAction::Read {
                table_name: "nocturne_notes_items",
                column_name: "id",
            },
            Some("temp"),
        ),
        at(
            AuthAction::Read {
                table_name: "sqlite_master",
                column_name: "sql",
            },
            Some("main"),
        ),
        at(
            AuthAction::Function {
                function_name: "load_extension",
            },
            None,
        ),
        at(
            AuthAction::Transaction {
                operation: TransactionOperation::Begin,
            },
            None,
        ),
    ];
    for c in &no {
        assert!(decide(P, c).is_err(), "{:?}", c.action);
    }
    let ok = at(
        AuthAction::Insert {
            table_name: "Nocturne_Notes_Items",
        },
        Some("main"),
    );
    assert!(decide(P, &ok).is_ok());
}
