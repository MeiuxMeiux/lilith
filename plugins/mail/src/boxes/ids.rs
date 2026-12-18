//! Header and subject helpers for threading: `<id>` tokens and normalized subjects.

/// Every `<id>` token in a header value.
pub fn msg_ids(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(a) = rest.find('<') {
        let tail = &rest[a + 1..];
        let Some(b) = tail.find(['>', '<']) else {
            break;
        };
        let id = &tail[..b];
        if tail.as_bytes()[b] == b'>' && !id.is_empty() && !id.contains(char::is_whitespace) {
            out.push(format!("<{id}>"));
        }
        rest = &tail[b..];
    }
    out
}

/// Drop leading Re:/Fwd:/Aw:/Sv: (with optional `[n]`), fold case and spaces.
pub fn norm_subject(s: &str) -> String {
    let mut t = s.trim();
    loop {
        let low = t.to_ascii_lowercase();
        let Some(p) = ["re", "fwd", "fw", "aw", "sv"]
            .iter()
            .find(|p| low.starts_with(**p))
        else {
            break;
        };
        let mut r = t[p.len()..].trim_start();
        if r.starts_with('[') {
            match r.find(']') {
                Some(e) if r[1..e].chars().all(|c| c.is_ascii_digit()) => {
                    r = r[e + 1..].trim_start()
                }
                _ => break,
            }
        }
        match r.strip_prefix(':') {
            Some(x) => t = x.trim_start(),
            None => break,
        }
    }
    t.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
