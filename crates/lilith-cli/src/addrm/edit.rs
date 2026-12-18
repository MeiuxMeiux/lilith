//! Pure text edits for `lilith add` / `lilith remove`: lilith.toml `[product].plugins`,
//! the server crate's `[features]` (default list + one `<id> = [..]` per plugin, from
//! new/plugins.rs: requirements + `lilithd/<id>`) and the
//! generated `PLUGINS` const in the server's main.rs. toml_edit keeps comments and order.

use toml_edit::{value, Array, DocumentMut, Item};

/// Why a file could not be edited: it is not the shape `lilith new` writes.
#[derive(Debug, PartialEq)]
pub struct Shape(pub String);

fn parse(text: &str, what: &str) -> Result<DocumentMut, Shape> {
    text.parse::<DocumentMut>()
        .map_err(|e| Shape(format!("{what} is not valid toml: {}", e.message())))
}

fn has(a: &Array, id: &str) -> bool {
    a.iter().any(|v| v.as_str() == Some(id))
}

fn set(a: &mut Array, id: &str, on: bool) {
    if on && !has(a, id) {
        a.push(id);
    } else if !on {
        a.retain(|v| v.as_str() != Some(id));
        // the old second item carried ", "'s space; a one-line array starts tight
        if let Some(first) = a.get_mut(0) {
            let d = first.decor_mut();
            if d.prefix()
                .and_then(|p| p.as_str())
                .is_some_and(|p| !p.contains('\n'))
            {
                d.set_prefix("");
            }
        }
    }
}

fn strings(a: &Array) -> Vec<String> {
    a.iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect()
}

/// lilith.toml with `id` added to (or dropped from) `[product].plugins`.
pub fn manifest(text: &str, id: &str, on: bool) -> Result<String, Shape> {
    let mut doc = parse(text, "lilith.toml")?;
    let list = doc
        .get_mut("product")
        .and_then(Item::as_table_like_mut)
        .and_then(|t| t.get_mut("plugins"))
        .and_then(Item::as_array_mut)
        .ok_or_else(|| Shape("lilith.toml has no [product] plugins = [..] list".into()))?;
    set(list, id, on);
    Ok(doc.to_string())
}

/// `[paths].<key>` of lilith.toml (or `default`); must stay relative and inside.
pub fn rel_path(text: &str, key: &str, default: &str) -> Result<String, Shape> {
    let doc = parse(text, "lilith.toml")?;
    let dir = doc
        .get("paths")
        .and_then(|p| p.get(key))
        .map_or(Some(default), Item::as_str)
        .ok_or_else(|| Shape(format!("lilith.toml [paths] {key} is not a string")))?;
    let bad = dir.is_empty() || dir.starts_with('/') || dir.split('/').any(|c| c == "..");
    if bad {
        return Err(Shape(format!(
            "[paths] {key} {dir:?} must be a relative path"
        )));
    }
    Ok(dir.to_string())
}

/// Server Cargo.toml with feature `id` declared and in `default` (or both dropped).
/// Returns the new text and the enabled (default) features in order.
pub fn features(text: &str, id: &str, on: bool) -> Result<(String, Vec<String>), Shape> {
    let mut doc = parse(text, "server Cargo.toml")?;
    let table = doc
        .get_mut("features")
        .and_then(Item::as_table_mut)
        .ok_or_else(|| Shape("server Cargo.toml has no [features] table".into()))?;
    let default = table
        .get_mut("default")
        .and_then(Item::as_array_mut)
        .ok_or_else(|| Shape("server Cargo.toml has no features.default list".into()))?;
    set(default, id, on);
    let enabled = strings(default);
    if !on {
        table.remove(id);
    } else if !table.contains_key(id) {
        let deps = crate::new::plugins::feature(id);
        table.insert(
            id,
            value(deps.iter().map(String::as_str).collect::<Array>()),
        );
    }
    Ok((doc.to_string(), enabled))
}

/// [`manifest`] then [`features`] for each of `ids` in order: (lilith.toml, Cargo.toml,
/// enabled features).
pub fn all(toml: &str, cargo: &str, ids: &[String], on: bool) -> Result<Edited, Shape> {
    let (mut t, mut c, mut enabled) = (toml.to_string(), cargo.to_string(), Vec::new());
    for id in ids {
        t = manifest(&t, id, on)?;
        (c, enabled) = features(&c, id, on)?;
    }
    Ok((t, c, enabled))
}

pub type Edited = (String, String, Vec<String>);

const PLUGINS: &str = "const PLUGINS: &[(&str, bool)] = ";

/// main.rs with the generated `PLUGINS` const listing exactly `enabled`. `None` when the
/// file no longer has the generated shape (left as is, reported as a note).
pub fn main_rs(text: &str, enabled: &[String]) -> Option<String> {
    let start = text.find(PLUGINS)? + PLUGINS.len();
    let end = start + text[start..].find("];")? + 1;
    let body = crate::new::render::plugins_rs(enabled);
    Some(format!("{}{body}{}", &text[..start], &text[end..]))
}
