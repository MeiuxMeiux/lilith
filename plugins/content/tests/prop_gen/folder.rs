//! Random portable folders for prop_portable: node files (one in four hostile: bad words,
//! wrong types, unknown keys), nested under earlier nodes, plus a byte snapshot of a tree.
use super::json::body;
use super::junk::junk;
use super::strs::{label, one_of, text};
use super::Rng;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

const KINDS: &[&str] = &["page", "post", "area", "section"];
const STATUS: &[&str] = &["draft", "published", "scheduled", "archived"];
const SLUGS: &[&str] = &["moon", "dusk", "a-b", "x_1", "Nocturne", "lune"];

/// A pick from `xs`; in hostile mode sometimes hostile text instead.
fn word(r: &mut Rng, hostile: bool, xs: &[&str]) -> String {
    if hostile {
        one_of(r, xs)
    } else {
        r.pick(xs).to_string()
    }
}

/// One node file: mostly well-formed; one in four is hostile (bad words, wrong types).
pub fn node(r: &mut Rng, i: usize, parent: &str, slug: &str) -> Value {
    let h = r.one_in(4);
    let mut settings = BTreeMap::new();
    for _ in 0..r.below(3) {
        settings.insert(word(r, h, &["theme", "comments.on", "a-b"]), text(r));
    }
    let mut v = json!({"id": format!("01PROP{i}"), "kind": word(r, h, KINDS), "slug": slug,
        "parent": parent, "title": text(r), "status": word(r, h, STATUS), "order": r.below(5),
        "settings": settings, "body": body(r)});
    if r.one_in(2) {
        v["publish_at"] = json!(r.below(10_000));
    }
    if h && r.one_in(2) {
        let k = *r.pick(&[
            "id", "kind", "slug", "parent", "title", "status", "order", "body",
        ]);
        v[k] = junk(r, 0);
    }
    if h && r.one_in(4) {
        v[label(r)] = junk(r, 0);
    }
    v
}

/// A random folder: up to 6 nodes, children under earlier nodes; returns their count.
pub fn folder(r: &mut Rng, dir: &Path) -> usize {
    let mut paths: Vec<String> = vec![];
    let n = r.below(7);
    for i in 0..n {
        let parent = match (paths.is_empty(), r.below(3)) {
            (false, 0) => r.pick(&paths).clone(),
            _ => String::new(),
        };
        let slug = format!("{}{i}", r.pick(SLUGS));
        let path = if parent.is_empty() {
            slug.clone()
        } else {
            format!("{parent}/{slug}")
        };
        let file = dir.join(format!("{path}.json"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let v = node(r, i, &parent, &slug);
        let bytes = if r.one_in(40) {
            text(r).into_bytes()
        } else {
            v.to_string().into_bytes()
        };
        std::fs::write(file, bytes).unwrap();
        paths.push(path);
    }
    n
}

/// Every file under `dir` (relative path -> bytes).
pub fn snapshot(dir: &Path, rel: &str, out: &mut BTreeMap<String, Vec<u8>>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let name = format!("{rel}{}", e.file_name().to_string_lossy());
        if e.path().is_dir() {
            snapshot(&e.path(), &format!("{name}/"), out);
        } else {
            out.insert(name, std::fs::read(e.path()).unwrap());
        }
    }
}
