//! Snapshots for comparisons: folder files and byte-level content rows.

use std::collections::BTreeMap;
use std::path::Path;

use lilith_store::Store;

/// Every file under `dir` (relative path -> text).
pub fn files(dir: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let rel = p
                    .strip_prefix(dir)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, std::fs::read_to_string(&p).unwrap());
            }
        }
    }
    out
}

/// Every content row, every column, quoted: a byte-level picture of the install.
pub fn rows(store: &Store) -> Vec<String> {
    let q = [
        "SELECT quote(id)||quote(parent_id)||quote(kind)||quote(slug)||quote(slug_key)||quote(title)
         ||quote(position)||quote(status)||quote(publish_at)||quote(published_at)
         ||quote(created_at)||quote(updated_at) FROM content_nodes ORDER BY id",
        "SELECT quote(node_id)||quote(key)||quote(value)||quote(updated_at)
         FROM content_settings ORDER BY node_id, key",
        "SELECT quote(node_id)||quote(rev)||quote(body)||quote(author)||quote(restored_from)
         ||quote(created_at) FROM content_revisions ORDER BY node_id, rev",
    ];
    store
        .read(|c| {
            let mut out = Vec::new();
            for sql in q {
                let r: Vec<(String,)> = c.all(sql, [])?;
                out.extend(r.into_iter().map(|(s,)| s));
            }
            Ok(out)
        })
        .unwrap()
}
