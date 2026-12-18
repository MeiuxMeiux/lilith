//! Input rules for `lilith new`: every value that reaches a path or a template.

pub const TARGETS: &[&str] = &["web", "desktop"];

/// Same rule as plugin ids: `[a-z][a-z0-9-]*`, at most 48 bytes, no trailing or doubled '-'.
pub fn valid_name(s: &str) -> bool {
    crate::plugin_new::valid_id(s)
}

/// Lowercase DNS name: 2+ labels of `[a-z0-9-]`, no edge '-', at most 253 bytes.
pub fn valid_domain(s: &str) -> bool {
    let label = |l: &str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    };
    s.len() <= 253 && s.split('.').count() >= 2 && s.split('.').all(label)
}
