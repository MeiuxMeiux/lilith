//! The contract suite itself: a good plugin passes, broken ones fail with named reasons.

mod common;
mod contract;

use std::sync::Arc;

use contract::{run, Failure};
use lilith_sdk::{JobHandler, MigrationSrc, Plugin};

struct Broken;

impl Plugin for Broken {
    fn manifest(&self) -> &'static str {
        include_str!("fixtures/broken/plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        let (sql1, sql2) = (
            include_str!("fixtures/broken/foreign.sql.fx"),
            include_str!("fixtures/broken/drop.sql.fx"),
        );
        vec![
            MigrationSrc {
                version: 1,
                sql: sql1,
            },
            MigrationSrc {
                version: 2,
                sql: sql2,
            },
        ]
    }
    fn jobs(&self) -> Vec<JobHandler> {
        vec![JobHandler::new("digest", |_| Ok(()))]
    }
}

fn checks(f: &[Failure]) -> Vec<&str> {
    f.iter().map(|f| f.check).collect()
}

#[test]
fn guestbook_fixture_passes() {
    let f = run(Arc::new(common::Guestbook::default()), &["/hello"]);
    assert!(f.is_empty(), "{f:#?}");
}

#[test]
fn broken_fixture_fails_with_named_reasons() {
    let f = run(Arc::new(Broken), &[]);
    assert_eq!(checks(&f), ["prefix", "additive", "prefix"], "{f:#?}");
    assert!(f[0].reason.starts_with("migration v1:"), "{f:#?}");
    assert!(f[0].reason.contains("guestbook_entries"), "{f:#?}");
    assert!(
        f[1].reason.contains("migration v2: ALTER ... DROP"),
        "{f:#?}"
    );
    assert!(f[2].reason.contains("job kind \"digest\""), "{f:#?}");
}

#[test]
fn bad_manifest_and_missing_capability_are_named() {
    let bad = common::Guestbook {
        manifest: common::manifest_with("api = \"1.0\"", "api = \"2.0\""),
        ..Default::default()
    };
    let f = run(Arc::new(bad), &["/hello"]);
    assert_eq!(checks(&f), ["manifest"], "{f:#?}");
    let caps =
        "capabilities = [\"store:own\", \"http:routes\", \"jobs\", \"events\", \"mail:send\"]";
    let undeclared = common::Guestbook {
        manifest: common::manifest_with(caps, "capabilities = [\"store:own\", \"mail:send\"]"),
        ..Default::default()
    };
    let f = run(Arc::new(undeclared), &["/hello"]);
    assert_eq!(checks(&f), ["register"], "{f:#?}");
    assert!(f[0].reason.contains("http:routes"), "{f:#?}");
}

#[test]
fn a_probe_that_is_not_a_route_is_named() {
    let f = run(Arc::new(common::Guestbook::default()), &["/nope"]);
    assert_eq!(checks(&f), ["inert"], "{f:#?}");
    assert!(f[0].reason.contains("/nope"), "{f:#?}");
}
