//! One log line format for every lilith binary (server, CLI, later desktop):
//! `ts level target msg k=v...`, UTC RFC 3339 with milliseconds, one line per event.
//!
//! Values go through [`Value`]; only plain types implement it, so a secret type cannot be
//! formatted by accident. Wrap anything sensitive in [`Redacted`]: it prints `[redacted]`.

use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub use crate::log_time::rfc3339_ms;

/// Severity, printed lowercase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warn => "warn",
            Level::Info => "info",
            Level::Debug => "debug",
        }
    }
}

/// A loggable value. Implemented for text, numbers and bools only.
pub trait Value {
    fn text(&self) -> String;
}

macro_rules! plain {
    ($($t:ty),*) => { $(impl Value for $t { fn text(&self) -> String { self.to_string() } })* };
}
plain!(&str, String, bool, u8, u16, u32, u64, usize, i32, i64);

/// Wraps a secret (or anything sensitive); always prints `[redacted]`.
pub struct Redacted<T>(pub T);

impl<T> std::fmt::Debug for Redacted<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[redacted]")
    }
}

impl<T> Value for Redacted<T> {
    fn text(&self) -> String {
        "[redacted]".into()
    }
}

/// Escape control characters, `"` and `\`; quote when empty or holding space, `=` or `"`.
fn quoted(s: &str) -> String {
    let mut esc = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => esc.push_str("\\\""),
            '\\' => esc.push_str("\\\\"),
            '\n' => esc.push_str("\\n"),
            '\r' => esc.push_str("\\r"),
            '\t' => esc.push_str("\\t"),
            c if c.is_control() => esc.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => esc.push(c),
        }
    }
    let plain = !s.is_empty() && esc == s && !s.contains([' ', '=']);
    if plain {
        esc
    } else {
        format!("\"{esc}\"")
    }
}

/// Format one line. `msg` is escaped (never quoted) so the event stays on one line.
pub fn line(
    at: SystemTime,
    level: Level,
    target: &str,
    msg: &str,
    kv: &[(&str, &dyn Value)],
) -> String {
    let m = quoted(msg);
    let m = m
        .strip_prefix('"')
        .and_then(|x| x.strip_suffix('"'))
        .unwrap_or(&m);
    let mut out = format!("{} {} {target} {m}", rfc3339_ms(at), level.as_str());
    for (k, v) in kv {
        out.push_str(&format!(" {k}={}", quoted(&v.text())));
    }
    out
}

/// Format at the current time and print to stderr.
pub fn emit(level: Level, target: &str, msg: &str, kv: &[(&str, &dyn Value)]) {
    eprintln!("{}", line(SystemTime::now(), level, target, msg, kv));
}

/// The golden line every binary must reproduce from [`sample`].
pub const GOLDEN: &str = "2026-11-21T14:28:40.123Z warn lilithd::crashguard safe mode on \
    product=Nocturne streak=3 note=\"a b=c\" key=[redacted] empty=\"\"";

/// A fixed line exercising quoting and redaction (golden test input).
pub fn sample() -> String {
    let at = UNIX_EPOCH + Duration::from_millis(1_795_271_320_123);
    let kv: [(&str, &dyn Value); 5] = [
        ("product", &"Nocturne".to_string()),
        ("streak", &3u32),
        ("note", &"a b=c"),
        ("key", &Redacted("not-a-real-value")),
        ("empty", &""),
    ];
    line(at, Level::Warn, "lilithd::crashguard", "safe mode on", &kv)
}

/// Print [`sample`] to stderr (binaries expose it for the cross-binary golden test).
pub fn print_sample() -> ExitCode {
    eprintln!("{}", sample());
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_line() {
        assert_eq!(sample(), GOLDEN);
    }

    #[test]
    fn one_line_always() {
        let l = line(UNIX_EPOCH, Level::Error, "t", "a\nb", &[("v", &"x\ny\"z")]);
        assert_eq!(l, "1970-01-01T00:00:00.000Z error t a\\nb v=\"x\\ny\\\"z\"");
        assert!(!l.contains('\n'));
    }
}
