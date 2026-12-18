//! Doctor's `lilith_link` check (REL-14): which way the product links the lilith crates.
//! Path mode passes while its checkout is there; git mode passes with its URL and tag;
//! manifests that disagree (or a path with no checkout behind it) warn with a relink line.

use super::Check;
use crate::new::link::Link;
use crate::relink::{describe, scan};
use std::path::Path;

const FIX: &str =
    "lilith relink --lilith-path <checkout>, or lilith relink --lilith-git <url> --lilith-tag <tag>";

/// None when no manifest under `repo` names a lilith crate.
pub fn check(repo: &Path) -> Option<Check> {
    let found = scan::scan(repo);
    let n = found.len();
    let mut links: Vec<Link> = Vec::new();
    for (m, k, l) in &found {
        match l {
            Ok(l) if !links.contains(l) => links.push(l.clone()),
            Ok(_) => {}
            Err(e) => {
                let m = m.strip_prefix(repo).unwrap_or(m).display();
                return Some(Check::warn("lilith_link", format!("{m} {k}: {e}"), FIX));
            }
        }
    }
    match links.as_slice() {
        [] => None,
        [one] => {
            let (mode, src) = describe(one);
            let detail = format!("{mode} mode: {src} ({n} deps)");
            match one {
                Link::Path(p) if !p.join("crates/lilith-sdk/Cargo.toml").is_file() => {
                    Some(Check::warn(
                        "lilith_link",
                        format!("{detail}; no lilith checkout there"),
                        FIX,
                    ))
                }
                _ => Some(Check::pass("lilith_link", detail)),
            }
        }
        many => {
            let all: Vec<String> = many.iter().map(|l| describe(l).1).collect();
            let detail = format!("mixed: {} ({n} deps)", all.join(" | "));
            Some(Check::warn("lilith_link", detail, FIX))
        }
    }
}
