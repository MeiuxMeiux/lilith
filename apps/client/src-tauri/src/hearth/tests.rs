//! HEARTH-05a: the stdout parser, the backoff and the redacted status.
//! The supervisor runs in tests_run.rs (scratch child) and tests_real.rs (lilithd).

#[path = "tests_real.rs"]
mod tests_real;
#[path = "tests_run.rs"]
mod tests_run;
#[path = "tests_tray.rs"]
mod tests_tray;

use super::{parse_line, Backoff, Line, Status};

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

#[test]
fn only_exact_token_and_setup_lines_are_kept() {
    assert_eq!(
        parse_line(&format!("lilithd: hearth-token {TOKEN}\n")),
        Line::Token(TOKEN.into())
    );
    assert_eq!(parse_line("lilithd: hearth-token abc"), Line::Other);
    assert_eq!(
        parse_line(&format!("lilithd: hearth-token {}", "z".repeat(64))),
        Line::Other
    );
    let link = "http://localhost:8787/admin/setup#Ab_c-9";
    assert_eq!(parse_line(&format!("  {link}")), Line::Setup(link.into()));
    assert_eq!(
        parse_line("https://evil.example/admin/setup#x"),
        Line::Other
    );
    assert_eq!(
        parse_line("http://localhost:1/admin/setup#a b"),
        Line::Other
    );
    assert_eq!(parse_line("http://localhost:1/admin/setup#"), Line::Other);
    assert_eq!(parse_line("lilithd: no owner yet."), Line::Other);
}

#[test]
fn backoff_doubles_to_the_cap() {
    let b = Backoff::default();
    let s = |n| b.delay(n).as_secs();
    assert_eq!([s(0), s(1), s(2), s(4), s(5), s(40)], [1, 2, 4, 16, 30, 30]);
}

#[test]
fn status_debug_never_prints_the_token() {
    let st = Status {
        token: Some(TOKEN.into()),
        setup: Some("http://x".into()),
        ..Status::default()
    };
    let d = format!("{st:?}");
    assert!(
        !d.contains(TOKEN) && !d.contains("http://x") && d.contains("<set>"),
        "{d}"
    );
}
