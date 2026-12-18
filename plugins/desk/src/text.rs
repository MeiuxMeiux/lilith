//! Body text for the checklist: words and link targets pulled from content blocks
//! (parsed with content's own [`ContentBlock`]), plus the affiliate, email and phone scans.

use lilith_plugin_content::blocks::Mark;
use lilith_plugin_content::ContentBlock as B;
use serde_json::Value;

/// Query keys that tag a link for affiliate payouts.
pub const AFFILIATE_KEYS: &[&str] = &[
    "tag",
    "aff",
    "affid",
    "aff_id",
    "affiliate",
    "affiliate_id",
    "ref",
    "ref_id",
    "partner",
    "partner_id",
    "clickid",
    "irclickid",
    "subid",
    "sub_id",
];
/// Hosts that are affiliate redirectors by themselves.
pub const AFFILIATE_HOSTS: &[&str] = &["amzn.to", "go.skimresources.com", "shareasale.com"];

/// Visible text and link targets of a block document (columns walked, depth-capped).
pub fn collect(doc: &[Value]) -> (String, Vec<String>) {
    let (mut text, mut links) = (String::new(), Vec::new());
    walk(doc, &mut text, &mut links, 0);
    (text, links)
}

fn put(t: &mut String, s: &str) {
    t.push_str(s);
    t.push('\n');
}

fn walk(doc: &[Value], t: &mut String, l: &mut Vec<String>, depth: usize) {
    for v in doc {
        match B::parse(v) {
            Some(B::RichText { spans }) => {
                let line: Vec<&str> = spans.iter().map(|s| s.text.as_str()).collect();
                put(t, &line.concat());
                for m in spans.iter().flat_map(|s| &s.marks) {
                    if let Mark::Link { href } = m {
                        l.push(href.clone());
                    }
                }
            }
            Some(B::Heading { text, .. } | B::Plugin { text, .. }) => put(t, &text),
            Some(B::Quote { text, cite }) => {
                put(t, &format!("{text} {}", cite.unwrap_or_default()))
            }
            Some(B::List { items, .. }) => put(t, &items.join("\n")),
            Some(B::Hero { title, text, cta }) => {
                put(t, &format!("{title}\n{text}"));
                l.extend(cta.map(|c| c.href));
            }
            Some(B::Cta(c)) => {
                put(t, &c.label);
                l.push(c.href);
            }
            Some(B::Embed { url, .. }) => l.push(url),
            Some(B::Columns { columns }) if depth < 4 => {
                for col in &columns {
                    walk(col, t, l, depth + 1);
                }
                continue;
            }
            _ => {}
        }
    }
}

/// Is `href` affiliate-tagged (known key in its query, or a redirector host)?
pub fn affiliate(href: &str) -> bool {
    let lower = href.to_ascii_lowercase();
    let rest = lower.split_once("://").map_or(lower.as_str(), |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    if AFFILIATE_HOSTS
        .iter()
        .any(|h| host == *h || host.ends_with(&format!(".{h}")))
    {
        return true;
    }
    let query = rest.split_once('?').map_or("", |(_, q)| q);
    let query = query.split('#').next().unwrap_or("");
    query.split('&').any(|kv| {
        let k = kv.split('=').next().unwrap_or("");
        AFFILIATE_KEYS.contains(&k)
    })
}

/// URLs written as plain text (`http://` or `https://` tokens).
pub fn bare_urls(text: &str) -> Vec<&str> {
    text.split_whitespace()
        .filter(|w| w.starts_with("http://") || w.starts_with("https://"))
        .collect()
}

/// Does `text` contain something shaped like an email address?
pub fn has_email(text: &str) -> bool {
    text.split(|c: char| c.is_whitespace() || "<>()[],;:\"'".contains(c))
        .any(|w| {
            let Some((user, domain)) = w.split_once('@') else {
                return false;
            };
            let domain = domain.trim_end_matches('.');
            let label =
                |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '-');
            !user.is_empty()
                && user
                    .chars()
                    .all(|c| c.is_alphanumeric() || "._%+-".contains(c))
                && domain.split('.').count() >= 2
                && domain.split('.').all(label)
        })
}

/// Does `text` contain a phone number: a run of digits and `+ - . ( )` or single
/// spaces holding at least 10 digits, or 8 when it starts with `+`?
pub fn has_phone(text: &str) -> bool {
    let mut run = String::new();
    let check = |run: &str| {
        let digits = run.chars().filter(char::is_ascii_digit).count();
        let run = run.trim_start();
        digits >= 10 || (run.starts_with('+') && digits >= 8)
    };
    let mut prev_space = false;
    for ch in text.chars() {
        let sep = "+-.()".contains(ch);
        if ch.is_ascii_digit() || sep || (ch == ' ' && !prev_space && !run.is_empty()) {
            run.push(ch);
            prev_space = ch == ' ';
            continue;
        }
        if check(&run) {
            return true;
        }
        run.clear();
        prev_space = false;
    }
    check(&run)
}
