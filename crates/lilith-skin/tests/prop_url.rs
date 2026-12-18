//! Q13-02a: the URL guard. Whatever it accepts is returned unchanged and no browser
//! reading (C0/space strip, tab/newline drop, up to 3 %-decodes) sees another scheme;
//! images never leave the origin.
mod prop_gen;
use lilith_skin::render::{safe_href, safe_src};
use prop_gen::run;
use prop_gen::strs::url;
use prop_gen::urls::browser_scheme;

/// `//host`, `/\host`, `\\host` after the same browser reading: another origin.
fn protocol_relative(u: &str) -> bool {
    let s: String = u
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    let s = s
        .replace("%2f", "/")
        .replace("%2F", "/")
        .replace("%5c", "\\")
        .replace("%5C", "\\");
    let mut c = s.chars();
    matches!((c.next(), c.next()), (Some('/' | '\\'), Some('/' | '\\')))
}

#[test]
fn accepted_urls_keep_an_allowed_scheme_under_every_reading() {
    run("url", |r| {
        let u = url(r);
        if let Some(h) = safe_href(&u) {
            if h != u {
                return Err(format!("href rewritten {u:?} -> {h:?}"));
            }
            let s = browser_scheme(&u);
            if s.as_deref()
                .is_some_and(|s| !matches!(s, "http" | "https" | "mailto" | "tel" | "sms"))
            {
                return Err(format!("href {u:?} reads as scheme {s:?}"));
            }
            if s.is_none() && protocol_relative(&u) {
                return Err(format!("href {u:?} is protocol-relative"));
            }
            if u.chars()
                .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
            {
                return Err(format!("href {u:?} kept control/space/backslash"));
            }
        }
        if let Some(s) = safe_src(&u) {
            if s != u || safe_href(&u).is_none() {
                return Err(format!("src {u:?} accepted but not as href"));
            }
            if browser_scheme(&u).is_some() || protocol_relative(&u) {
                return Err(format!("src {u:?} leaves the origin"));
            }
        }
        Ok(())
    });
}

#[test]
fn guard_is_deterministic_and_length_capped() {
    run("url-cap", |r| {
        let u = url(r);
        if safe_href(&u) != safe_href(&u) {
            return Err("nondeterministic".into());
        }
        let long = format!("/{}", "a".repeat(2048 + r.below(64)));
        safe_href(&long)
            .is_none()
            .then_some(())
            .ok_or_else(|| "over 2048 accepted".into())
    });
}
