//! Value pools for the plugin.toml generator: TOML quoting, hostile ids/paths
//! (traversal, absolute, NUL, very long), wrong-typed values, clean/hostile picks.
use super::strs::text;
use super::Rng;

/// Values aimed at ids and paths: traversal, absolute, NUL, case, length, separators.
#[rustfmt::skip]
const IDS: &[&str] = &[
    "../x", "..", "/etc/passwd", "C:\\x", "a/b", "a\\b", "a\0b", "\0", "nocturne-chat-", "-a",
    "a--b", "Nocturne", "9a", "a_b", "a.b", "", " ", "nocturne\u{202e}", "nocturne-chat",
    "nocturne_chat.post", "nocturne_chat.Post", "home", "settings", "owner", "admin",
];

/// A TOML basic string holding `s` exactly (controls as \u escapes).
pub fn q(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if c.is_control() => o.push_str(&format!("\\u{:04X}", c as u32)),
            c => o.push(c),
        }
    }
    o + "\""
}

pub fn pk<'a>(r: &mut Rng, xs: &[&'a str]) -> &'a str {
    xs[r.below(xs.len())]
}

/// A hostile id/path-ish string: pool, very long, or hostile text.
pub fn bad_id(r: &mut Rng) -> String {
    match r.below(8) {
        0 => "a".repeat(49 + r.below(5000)),
        1 => text(r),
        _ => r.pick(IDS).to_string(),
    }
}

/// A value of the wrong type for a string field (or a hostile string).
pub fn wrong(r: &mut Rng) -> String {
    match r.below(7) {
        0 => "42".into(),
        1 => "true".into(),
        2 => "[\"a\", 1]".into(),
        3 => "{ a = 1 }".into(),
        4 => "1979-05-27T07:32:00Z".into(),
        5 => "-9223372036854775808".into(),
        _ => q(&bad_id(r)),
    }
}

/// `good` in a clean manifest (rate >= 9), else any of `all` (hostile mode).
pub fn vary<'a>(r: &mut Rng, rate: usize, good: &'a str, all: &[&'a str]) -> &'a str {
    if rate < 9 {
        pk(r, all)
    } else {
        good
    }
}
