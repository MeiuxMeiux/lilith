//! How a browser would read a URL attribute, and the per-attribute URL rule.
use lilith_skin::render::{safe_href, safe_src};

/// Scheme a browser would see: C0/space stripped, tab/newline dropped, %-decoded x3.
pub fn browser_scheme(u: &str) -> Option<String> {
    let mut s: String = u
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    for _ in 0..3 {
        s = pct(&s);
    }
    let s = s
        .trim_start_matches(|c: char| c <= ' ' || c.is_whitespace())
        .to_ascii_lowercase();
    let head = &s[..s.find(['/', '?', '#', '\\']).unwrap_or(s.len())];
    head.find(':').map(|i| head[..i].to_string())
}

fn pct(s: &str) -> String {
    let b = s.as_bytes();
    let (mut o, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let h = |j: usize| b.get(j).and_then(|c| (*c as char).to_digit(16));
        match (b[i], h(i + 1), h(i + 2)) {
            (b'%', Some(x), Some(y)) => {
                o.push((x * 16 + y) as u8);
                i += 3;
            }
            (c, _, _) => {
                o.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&o).into_owned()
}

pub fn url_attr(tag: &str, a: &str, v: &str, hosts: &[&str]) -> Result<(), String> {
    let scheme = browser_scheme(v);
    if scheme
        .as_deref()
        .is_some_and(|s| !matches!(s, "http" | "https" | "mailto"))
    {
        return Err(format!("{tag} {a} scheme {scheme:?} in {v:?}"));
    }
    let ok = match (tag, a) {
        ("iframe", "src") => v
            .strip_prefix("https://")
            .and_then(|r| r.split_once("/embed/"))
            .is_some_and(|(h, id)| {
                hosts.contains(&h)
                    && !id.is_empty()
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            }),
        (_, "src") => safe_src(v).as_deref() == Some(v),
        ("form", "action") => v == "/p/tickets/new",
        _ => safe_href(v).as_deref() == Some(v),
    };
    ok.then_some(())
        .ok_or_else(|| format!("{tag} {a} refused by guard: {v:?}"))
}
