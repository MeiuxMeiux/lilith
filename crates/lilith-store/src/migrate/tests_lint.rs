//! Linter tests. Samples live in `tests/fixtures/*.sql.fx`, one per `@@` line, so the
//! repo's nowipe scan never sees destructive SQL in Rust source.

use super::{Error, Migration, EXIT_GUARD};

const DESTRUCTIVE: &str = include_str!("../../tests/fixtures/destructive.sql.fx");
const ADDITIVE: &str = include_str!("../../tests/fixtures/additive.sql.fx");

fn cases(fx: &str) -> Vec<&str> {
    let v: Vec<&str> = fx.split("\n@@\n").map(str::trim).collect();
    assert!(v.iter().all(|s| !s.is_empty()), "empty fixture case");
    v
}

#[test]
fn destructive_refused_with_exit_5() {
    let all = cases(DESTRUCTIVE);
    assert!(all.len() >= 16, "every pattern has a case");
    for sql in all {
        let err = Migration::new("nocturne", 1, sql).unwrap_err();
        assert!(matches!(err, Error::Destructive { .. }), "{sql}: {err}");
        assert_eq!(err.exit_code(), EXIT_GUARD, "{sql}");
    }
}

#[test]
fn additive_sql_passes_lint() {
    for sql in cases(ADDITIVE) {
        assert!(Migration::new("nocturne", 1, sql).is_ok(), "{sql}");
    }
}

#[test]
fn checksum_is_sha256_of_sql() {
    let m = Migration::new("nocturne", 1, "SELECT 1").unwrap();
    assert_eq!(m.checksum().len(), 64);
    assert_ne!(
        m.checksum(),
        Migration::new("nocturne", 1, "SELECT 2")
            .unwrap()
            .checksum()
    );
}
