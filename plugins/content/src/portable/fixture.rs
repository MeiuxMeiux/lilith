//! Fixture converter (W1-11 piece): the hand-written fixture pages (`pages/<slug>.toml`:
//! slug, title, summary, `[[blocks]]` of kind/heading/body/items) become a portable
//! folder that [`Portable::import`](super::Portable::import) reads. Pure file work: no
//! store, writes only a NEW folder. Every node is a published root page, except one whose
//! file still holds a `{{fill:` placeholder (DS-56): that one is a draft.
//!
//! Block mapping: `hero` (heading/body) -> hero; `links` -> links (`[[blocks.links]]` label/href/note);
//! `list` -> heading + list; `cta` -> heading + text + a cta link (label from `copy.toml`
//! `[cta].primary`); any other table that parses as a stored block passes through verbatim;
//! any other kind -> heading + text. `home` first, then `[nav]` order.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::{json, Value};

use super::doc::{media, stored, Doc};
use super::export::{file_text, write_new};
use super::{is_slug, markdown, PortError};

/// `published_at` (ms) stamped on every converted node, so output is deterministic.
pub const PUBLISHED_AT: i64 = 1_763_510_400_000;

fn bad(what: String) -> PortError {
    PortError::Corrupt(what)
}

fn read_toml(p: &Path) -> Result<toml::Table, PortError> {
    let text = fs::read_to_string(p)?;
    text.parse()
        .map_err(|e| bad(format!("{}: {e}", p.display())))
}

fn s<'a>(t: &'a toml::Table, k: &str) -> &'a str {
    t.get(k).and_then(|v| v.as_str()).unwrap_or("")
}

fn blocks(page: &toml::Table, cta: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let raw = page.get("blocks").and_then(|b| b.as_array());
    for b in raw.into_iter().flatten().filter_map(|b| b.as_table()) {
        let (kind, heading, body) = (s(b, "kind"), s(b, "heading"), s(b, "body"));
        if let Some(v) = stored(kind, b) {
            out.push(v); // first, so a hero written as title/text/cta keeps its cta
            continue;
        }
        if kind == "hero" {
            out.push(json!({"kind": "hero", "title": heading, "text": body}));
            continue;
        }
        if kind == "links" {
            // `[[blocks.links]]` tables pass through as the items (a links block)
            out.push(json!({"kind": "links", "title": heading, "items": b.get("links")}));
            continue;
        }
        out.push(json!({"kind": "heading", "level": 2, "text": heading}));
        if !body.is_empty() {
            out.push(json!({"kind": "rich_text", "spans": [{"text": body}]}));
        }
        if let Some(items) = b.get("items").and_then(|i| i.as_array()) {
            let items: Vec<&str> = items.iter().filter_map(|i| i.as_str()).collect();
            out.push(json!({"kind": "list", "ordered": false, "items": items}));
        }
        if kind == "cta" {
            out.push(json!({"kind": "cta", "label": cta, "href": "/pricing"}));
        }
    }
    out
}

/// The portable documents for the fixture at `root` (`pages/` + optional `copy.toml`),
/// sorted by path.
pub fn docs(root: &Path) -> Result<Vec<Doc>, PortError> {
    let copy = match root.join("copy.toml") {
        p if p.is_file() => read_toml(&p)?,
        _ => toml::Table::new(),
    };
    let cta = copy.get("cta").and_then(|c| c.as_table());
    let cta = cta.map(|c| s(c, "primary")).unwrap_or("Start");
    let nav: Vec<String> = copy
        .get("nav")
        .and_then(|n| n.get("items"))
        .and_then(|i| i.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str())
                .map(str::to_lowercase)
                .collect()
        })
        .unwrap_or_default();
    let mut out = Vec::new();
    let mut files: Vec<_> = fs::read_dir(root.join("pages"))?.collect::<Result<_, _>>()?;
    files.sort_by_key(|e| e.file_name());
    for e in files
        .iter()
        .filter(|e| e.path().extension().is_some_and(|x| x == "toml"))
    {
        let page = read_toml(&e.path())?;
        let held = fs::read_to_string(e.path())?.contains("{{fill:"); // DS-56: stays a draft
        let slug = s(&page, "slug").to_string();
        if !is_slug(&slug) {
            return Err(bad(format!("{}: bad slug {slug:?}", e.path().display())));
        }
        let order = match nav.iter().position(|n| *n == slug) {
            _ if slug == "home" => 0,
            Some(i) => i as i64 + 1,
            None => nav.len() as i64 + 1,
        };
        let summary = s(&page, "summary");
        let settings: BTreeMap<String, String> = match summary.is_empty() {
            true => BTreeMap::new(),
            false => BTreeMap::from([("summary".to_string(), summary.to_string())]),
        };
        let body = blocks(&page, cta);
        out.push(Doc {
            id: format!("fixture-{slug}"),
            kind: "page".into(),
            parent: String::new(),
            title: s(&page, "title").into(),
            status: if held { "draft" } else { "published" }.into(),
            order,
            publish_at: None,
            published_at: (!held).then_some(PUBLISHED_AT),
            settings,
            media: media(&body),
            body,
            slug,
        });
    }
    Ok(out)
}

/// Write the fixture at `root` as a portable folder at `dest` (must not exist; its
/// parent must). Returns the number of nodes written.
pub fn convert(root: &Path, dest: &Path) -> Result<usize, PortError> {
    let docs = docs(root)?;
    match fs::create_dir(dest) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(PortError::Exists(dest.to_path_buf()))
        }
        r => r?,
    }
    for d in &docs {
        write_new(&dest.join(format!("{}.json", d.slug)), &file_text(d)?)?;
        write_new(&dest.join(format!("{}.md", d.slug)), &markdown(d))?;
    }
    Ok(docs.len())
}
