//! `lilith add <organ>` (W1-40): grow a product by one organ (plus what it needs). Writes
//! only missing organ files (never overwrites: a differing file is a conflict), then adds
//! the organs to lilith.toml `[product].organs` and any crate to the workspace members.

use super::{disk, edit::Shape, guard, read};
use crate::contract::{Exit, Fail};
use crate::new::{opts::Opts, organs, render, write};
use serde_json::{json, Value};
use std::path::Path;
use toml_edit::{Array, DocumentMut, Item};

fn strs(doc: &DocumentMut, key: &str) -> Option<Vec<String>> {
    let a = doc.get("product")?.get(key)?.as_array()?;
    Some(
        a.iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect(),
    )
}

fn text(doc: &DocumentMut, key: &str) -> Option<String> {
    doc.get("product")?.get(key)?.as_str().map(String::from)
}

/// Organs on now: the manifest list, or (older scaffolds) those whose files all exist.
fn current(doc: &DocumentMut, dir: &Path) -> Vec<String> {
    strs(doc, "organs").unwrap_or_else(|| {
        let on = |g: &&organs::Organ| g.files.iter().all(|f| dir.join(f.0).is_file());
        organs::ORGANS
            .iter()
            .filter(on)
            .map(|g| g.id.to_string())
            .collect()
    })
}

fn push_all(a: &mut Array, ids: &[String]) {
    for id in ids {
        if !a.iter().any(|v| v.as_str() == Some(id)) {
            a.push(id.as_str());
        }
    }
}

fn add_organs(doc: &mut DocumentMut, ids: &[String]) -> Result<(), Shape> {
    let product = doc
        .get_mut("product")
        .and_then(Item::as_table_like_mut)
        .ok_or_else(|| Shape("lilith.toml has no [product] table".into()))?;
    if product.get("organs").is_none() {
        product.insert("organs", toml_edit::value(Array::new()));
    }
    let list = product.get_mut("organs").and_then(Item::as_array_mut);
    push_all(
        list.ok_or_else(|| Shape("[product] organs is not a list".into()))?,
        ids,
    );
    Ok(())
}

fn add_members(cargo: &str, members: &[String]) -> Result<String, Shape> {
    let mut doc: DocumentMut = cargo
        .parse()
        .map_err(|_| Shape("Cargo.toml is not valid toml".into()))?;
    let list = doc
        .get_mut("workspace")
        .and_then(|w| w.get_mut("members"))
        .and_then(Item::as_array_mut)
        .ok_or_else(|| Shape("Cargo.toml has no [workspace] members list".into()))?;
    push_all(list, members);
    Ok(doc.to_string())
}

pub fn run(id: &str, dir: &Path) -> Result<Value, Fail> {
    let shape = |e: Shape| guard(e.0);
    if let Some(why) = disk::dirty(dir, &["lilith.toml", "Cargo.toml"]) {
        return Err(guard(format!("refusing a dirty product: {why}")));
    }
    let toml = read(dir, "lilith.toml")?;
    let mut doc: DocumentMut = toml
        .parse()
        .map_err(|_| guard("lilith.toml is not valid toml"))?;
    let name = text(&doc, "name").ok_or_else(|| guard("lilith.toml has no [product] name"))?;
    let have = current(&doc, dir);
    let want = organs::resolve(&[id.to_string()]).map_err(|e| Fail::new(Exit::Usage, e))?;
    let new: Vec<String> = want
        .iter()
        .map(|g| g.id.to_string())
        .filter(|g| !have.contains(g))
        .collect();
    let o = Opts {
        domain: text(&doc, "domain").unwrap_or(format!("{name}.example")),
        skin: text(&doc, "skin").unwrap_or("nocturne".into()),
        plugins: strs(&doc, "plugins").unwrap_or_default(),
        targets: strs(&doc, "targets").unwrap_or_default(),
        profile: text(&doc, "profile").unwrap_or("custom".into()),
        organs: have.iter().chain(&new).cloned().collect(),
        kit: None,
        artist: None,
        dir: dir.to_path_buf(),
        lilith: crate::new::link::Link::Path(crate::new::libs::source_root()),
        name,
        json: false,
        yes: true,
        git: false,
    };
    let members: Vec<String> = want
        .iter()
        .filter(|g| new.iter().any(|n| n == g.id))
        .filter_map(|g| g.member.map(String::from))
        .collect();
    // validate both manifests before any file is written
    add_organs(&mut doc, &new).map_err(shape)?;
    let cargo = match members.is_empty() {
        true => None,
        false => Some(add_members(&read(dir, "Cargo.toml")?, &members).map_err(shape)?),
    };
    let files = render::organ_files(&o, &new);
    let r = write::apply(dir, &files, true, false)
        .map_err(|e| Fail::new(Exit::Internal, format!("{e:?}")))?;
    let mut d = json!({
        "organ": id, "action": "add", "dir": dir.display().to_string(),
        "summary": want.iter().find(|g| g.id == id).map(|g| g.summary),
        "added": new, "created": r.created, "unchanged": r.unchanged, "conflict": r.conflict,
    });
    if !r.conflict.is_empty() {
        let msg = format!("{} file(s) differ; none overwritten", r.conflict.len());
        return Err(Fail::new(Exit::Conflict, msg)
            .instruct("review data.conflict by hand; lilith never overwrites them")
            .with_data(d));
    }
    let mut changed = Vec::new();
    let mut put = |rel: &'static str, body: &str| {
        disk::replace(&dir.join(rel), body)
            .map(|_| changed.push(rel))
            .map_err(|e| Fail::new(Exit::Internal, format!("writing {rel}: {e}")))
    };
    if !new.is_empty() {
        put("lilith.toml", &doc.to_string())?;
    }
    if let Some(c) = &cargo {
        put("Cargo.toml", c)?;
    }
    d["changed"] = json!(changed);
    d["members"] = json!(members);
    Ok(d)
}
