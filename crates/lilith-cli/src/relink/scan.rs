//! Which lilith link a product's manifests carry, and the rewrite to another (REL-14). Only
//! the crates of new/libs.rs `LIBS` are touched; every other key stays as written (toml_edit).

use crate::new::{libs, link::Link};
use std::path::{Path, PathBuf};
use toml_edit::{DocumentMut, Item, Value};

const SOURCE_KEYS: &[&str] = &["path", "git", "tag", "branch", "rev"];
const TABLES: &[&str] = &["dependencies", "dev-dependencies", "build-dependencies"];
const SKIP: &[&str] = &["target", "node_modules"];

/// (crate, dir under the checkout) for every lilith crate a generated product may name.
pub fn known() -> Vec<(&'static str, &'static str)> {
    let mut v: Vec<_> = libs::LIBS
        .iter()
        .flat_map(|l| l.1.iter().map(|d| (d.0, d.1)))
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Every Cargo.toml under `repo`, three levels deep, skipping build and dot dirs.
pub fn manifests(repo: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(repo.to_path_buf(), 0)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let (p, n) = (e.path(), e.file_name().to_string_lossy().into_owned());
            if p.is_dir() && depth < 3 && !n.starts_with('.') && !SKIP.contains(&n.as_str()) {
                stack.push((p, depth + 1));
            } else if n == "Cargo.toml" && p.is_file() {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// The link one dependency entry names: `Ok(link)` for path or git + tag, `Err(text)` else.
fn entry_link(
    manifest_dir: &Path,
    dir: &str,
    v: &dyn toml_edit::TableLike,
) -> Result<Link, String> {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
    match (s("path"), s("git"), s("tag")) {
        (Some(p), None, _) => {
            let full = libs::absolute(&manifest_dir.join(p));
            let n = Path::new(dir).components().count();
            match full.ends_with(dir) {
                true => Ok(Link::Path(full.ancestors().nth(n).unwrap_or(&full).into())),
                false => Err(format!(
                    "path {} (not under a lilith checkout)",
                    full.display()
                )),
            }
        }
        (None, Some(url), Some(tag)) => Ok(Link::Git { url, tag }),
        (None, Some(url), None) => Err(format!("git {url} with no tag")),
        _ => Err("no path or git source".into()),
    }
}

/// Every lilith dependency: (manifest, crate, its link or why it has none).
pub type Found = (PathBuf, String, Result<Link, String>);

pub fn scan(repo: &Path) -> Vec<Found> {
    let known = known();
    let mut out = Vec::new();
    for m in manifests(repo) {
        let Some(doc) = read(&m) else { continue };
        let dir = m.parent().unwrap_or(repo);
        for t in TABLES.iter().filter_map(|t| doc.get(t)?.as_table_like()) {
            for (k, d) in known
                .iter()
                .filter_map(|k| Some((k, t.get(k.0)?.as_table_like()?)))
            {
                out.push((m.clone(), k.0.to_string(), entry_link(dir, k.1, d)));
            }
        }
    }
    out
}

/// Every lilith dep under `repo` to `to`: (changed manifests, deps). Temp file + rename, on change only.
pub fn rewrite(repo: &Path, to: &Link) -> Result<(Vec<PathBuf>, usize), String> {
    let known = known();
    let (mut changed, mut deps) = (Vec::new(), 0);
    for m in manifests(repo) {
        let Some(mut doc) = read(&m) else { continue };
        let dir = libs::absolute(m.parent().unwrap_or(repo));
        for t in TABLES {
            let Some(t) = doc.get_mut(t).and_then(|t| t.as_table_like_mut()) else {
                continue;
            };
            for (k, kdir) in &known {
                let Some(item) = t.get_mut(k) else { continue };
                let src: Value = format!("{{ {} }}", to.source(&dir, kdir))
                    .parse()
                    .map_err(|e| format!("{k}: {e}"))?;
                let Some(src) = src.as_inline_table() else {
                    continue;
                };
                if set_source(item, src) {
                    deps += 1;
                }
            }
        }
        let text = doc.to_string();
        if std::fs::read_to_string(&m).ok().as_deref() != Some(text.as_str()) {
            let tmp = m.with_extension("toml.relink");
            std::fs::write(&tmp, &text).map_err(|e| format!("{}: {e}", tmp.display()))?;
            std::fs::rename(&tmp, &m).map_err(|e| format!("{}: {e}", m.display()))?;
            changed.push(m);
        }
    }
    Ok((changed, deps))
}

/// New source keys first in one dependency entry; false for a bare version string.
fn set_source(item: &mut Item, src: &toml_edit::InlineTable) -> bool {
    if let Some(Value::InlineTable(t)) = item.as_value_mut() {
        let mut n = src.clone();
        for (k, v) in t.iter().filter(|(k, _)| !SOURCE_KEYS.contains(k)) {
            n.insert(k, v.clone());
        }
        n.fmt();
        *t = n;
        return true;
    }
    let Some(t) = item.as_table_like_mut() else {
        return false;
    };
    for k in SOURCE_KEYS {
        t.remove(k);
    }
    for (k, v) in src.iter() {
        t.insert(k, Item::Value(v.clone()));
    }
    true
}

fn read(m: &Path) -> Option<DocumentMut> {
    std::fs::read_to_string(m).ok()?.parse().ok()
}
