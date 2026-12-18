//! Outputs: CHANGELOG.md text, the public page (skin blocks -> HTML, escaped by the
//! skin) and the in-app "what's new" JSON feed. All start from
//! [`Changelog::releases`]; the page and feed show published releases only.

use lilith_skin::render::Block;
use serde_json::{json, Value};

use crate::conv::Kind;
use crate::log::{Changelog, EntryView, ReleaseView, Result};
use crate::release::UNRELEASED;

/// Most releases in the "what's new" feed.
pub const FEED_CAP: usize = 10;

/// Backslash-escape characters Markdown would read as markup or raw HTML.
pub fn md_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(
            c,
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|'
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn heading(r: &ReleaseView) -> String {
    match (r.version.as_str(), r.date.as_str()) {
        (UNRELEASED, _) => "Unreleased".into(),
        (v, "") => v.into(),
        (v, d) => format!("{v} - {d}"),
    }
}

/// One entry as plain text (scope prefix, card ids); callers escape for their medium.
pub fn line(e: &EntryView) -> String {
    let mut s = String::new();
    if !e.scope.is_empty() {
        s.push_str(&e.scope);
        s.push_str(": ");
    }
    s.push_str(&e.text);
    if !e.cards.is_empty() {
        s.push_str(&format!(" ({})", e.cards.join(", ")));
    }
    s
}

fn sections(r: &ReleaseView) -> impl Iterator<Item = (Kind, Vec<&EntryView>)> {
    Kind::ALL.into_iter().filter_map(|k| {
        let v: Vec<&EntryView> = r.entries.iter().filter(|e| e.kind == k).collect();
        (!v.is_empty()).then_some((k, v))
    })
}

impl Changelog {
    /// CHANGELOG.md text. `published_only = false` includes drafts and unreleased (the
    /// file the owner reviews before publishing).
    pub fn markdown(&self, published_only: bool) -> Result<String> {
        let mut out = String::from("# Changelog\n");
        for r in self.releases(published_only)? {
            out.push_str(&format!("\n## {}\n", md_escape(&heading(&r))));
            for (k, es) in sections(&r) {
                out.push_str(&format!("\n### {}\n\n", k.label()));
                for e in es {
                    let short: String = e.id.chars().take(7).collect();
                    out.push_str(&format!("- {} ({short})\n", md_escape(&line(e))));
                }
            }
        }
        Ok(out)
    }

    /// The public page as skin blocks (published releases only).
    pub fn page_blocks(&self) -> Result<Vec<Block>> {
        let mut out = vec![Block::Heading {
            level: 1,
            text: "Changelog".into(),
        }];
        for r in self.releases(true)? {
            out.push(Block::Heading {
                level: 2,
                text: heading(&r),
            });
            for (k, es) in sections(&r) {
                out.push(Block::Heading {
                    level: 3,
                    text: k.label().into(),
                });
                out.push(Block::List {
                    ordered: false,
                    items: es.into_iter().map(line).collect(),
                });
            }
        }
        if out.len() == 1 {
            out.push(Block::Paragraph {
                text: "Nothing shipped yet.".into(),
            });
        }
        Ok(out)
    }

    /// The public page HTML (all markup from the skin renderer).
    pub fn page(&self) -> Result<String> {
        Ok(self.page_blocks()?.iter().map(Block::html).collect())
    }

    /// The in-app "what's new" feed: newest published releases first, capped.
    pub fn whats_new(&self) -> Result<Value> {
        let mut rels = self.releases(true)?;
        rels.truncate(FEED_CAP);
        let items: Vec<Value> = rels
            .iter()
            .map(|r| {
                let entries: Vec<Value> = r
                    .entries
                    .iter()
                    .map(|e| {
                        json!({ "id": e.id, "kind": e.kind.as_str(), "scope": e.scope,
                                "text": e.text, "cards": e.cards })
                    })
                    .collect();
                json!({ "version": r.version, "date": r.date, "entries": entries })
            })
            .collect();
        let latest = rels.first().map(|r| r.version.clone());
        Ok(json!({ "latest": latest, "releases": items }))
    }
}
