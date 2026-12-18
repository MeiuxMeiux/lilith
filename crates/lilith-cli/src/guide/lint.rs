//! Guide lint: every picture a page names exists, every picture in `shots/` is used,
//! every picture has alt text and stays inside `shots/`, every page has a title.

use super::parse;
use crate::doctor::Check;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub const PICS: &[&str] = &["png", "jpg", "jpeg", "webp", "svg", "gif"];

/// The guide pages (`docs/guide/*.md`, by name) as (slug, path, text).
pub fn pages(guide: &Path) -> Vec<(String, PathBuf, String)> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(guide)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .collect();
    v.sort();
    v.into_iter()
        .filter_map(|p| {
            let slug = p.file_stem()?.to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&p).ok()?;
            Some((slug, p, text))
        })
        .collect()
}

/// Picture files in `shots/` (by name).
pub fn shots(guide: &Path) -> BTreeSet<String> {
    std::fs::read_dir(guide.join("shots"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            let ext = Path::new(&n)
                .extension()?
                .to_string_lossy()
                .to_ascii_lowercase();
            PICS.contains(&ext.as_str()).then_some(n)
        })
        .collect()
}

pub fn run(guide: &Path) -> Vec<Check> {
    let pages = pages(guide);
    if pages.is_empty() {
        return vec![Check::fail(
            "guide",
            format!("no pages in {}", guide.display()),
            "add docs/guide/01-start.md (lilith add thoth)",
        )];
    }
    let have = shots(guide);
    let mut used = BTreeSet::new();
    let mut out = vec![Check::pass(
        "guide",
        format!("{} page(s), {} picture(s)", pages.len(), have.len()),
    )];
    for (slug, _, text) in &pages {
        if parse::page(slug, text).title.is_empty() {
            out.push(Check::fail(
                "guide.title",
                format!("{slug}.md has no # title"),
                "start the page with `# Title`",
            ));
        }
        for (line, alt, src) in parse::refs(text) {
            let at = format!("{slug}.md:{line}");
            let Some(name) = src
                .strip_prefix("shots/")
                .filter(|n| !n.contains('/') && !n.is_empty())
            else {
                out.push(Check::fail(
                    "guide.path",
                    format!("{at}: {src:?} is outside shots/"),
                    "keep pictures in docs/guide/shots/",
                ));
                continue;
            };
            if alt.is_empty() {
                out.push(Check::fail(
                    "guide.alt",
                    format!("{at}: {src} has no alt text"),
                    "describe the picture in the [brackets]",
                ));
            }
            if have.contains(name) {
                used.insert(name.to_string());
            } else {
                out.push(Check::fail(
                    "guide.missing",
                    format!("{at}: {src} does not exist"),
                    "run `just shots` or fix the name",
                ));
            }
        }
    }
    for n in have.difference(&used) {
        out.push(Check::fail(
            "guide.unused",
            format!("shots/{n} is not used by any page"),
            "use it in a page or move it out of shots/",
        ));
    }
    out
}
