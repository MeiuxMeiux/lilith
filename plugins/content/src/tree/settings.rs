//! Per-node settings with inheritance: a child's value overrides its parent's, resolved
//! on read by walking to the nearest ancestor that sets the key. Clearing stores NULL
//! (= inherit again); no row is ever deleted.

use std::collections::BTreeMap;

use lilith_store::{params, Conn};

use super::nodes::get_in;
use super::{Error, Result, Tree};

/// A resolved value and the node it came from (the node itself or an ancestor).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub value: String,
    pub from: String,
}

/// Same bound as moves: a corrupt loop must not spin forever.
const MAX_DEPTH: usize = 10_000;

fn check_key(key: &str) -> Result<()> {
    let ok = (1..=64).contains(&key.len())
        && key
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'));
    if ok {
        Ok(())
    } else {
        Err(Error::BadKey(key.into()))
    }
}

/// `id` and its ancestors, nearest first.
fn lineage(c: &Conn<'_>, id: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let mut cur = Some(id.to_string());
    while let Some(n) = cur {
        if out.len() >= MAX_DEPTH {
            break;
        }
        cur = get_in(c, &n)?.parent;
        out.push(n);
    }
    Ok(out)
}

impl Tree {
    /// Set `key` on `id` (overrides every ancestor's value for this subtree).
    pub fn set_setting(&self, id: &str, key: &str, value: &str) -> Result<()> {
        self.put(id, key, Some(value))
    }

    /// Stop overriding `key` on `id`: it inherits from the nearest ancestor again.
    pub fn clear_setting(&self, id: &str, key: &str) -> Result<()> {
        self.put(id, key, None)
    }

    fn put(&self, id: &str, key: &str, value: Option<&str>) -> Result<()> {
        check_key(key)?;
        let now = self.now();
        self.write(|c| {
            get_in(c, id)?;
            c.execute(
                "INSERT INTO content_settings (node_id, key, value, updated_at)
                 VALUES (?1, ?2, ?3, ?4) ON CONFLICT (node_id, key)
                 DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                params![id, key, value, now],
            )?;
            Ok(())
        })
    }

    /// The effective value of `key` on `id`: its own, else the nearest ancestor's.
    pub fn setting(&self, id: &str, key: &str) -> Result<Option<Resolved>> {
        check_key(key)?;
        self.read(|c| {
            for n in lineage(c, id)? {
                let v: Option<(Option<String>,)> = c.opt(
                    "SELECT value FROM content_settings WHERE node_id = ?1 AND key = ?2",
                    params![n, key],
                )?;
                if let Some((Some(value),)) = v {
                    return Ok(Some(Resolved { value, from: n }));
                }
            }
            Ok(None)
        })
    }

    /// Every effective setting on `id`, each with the node it came from.
    pub fn settings(&self, id: &str) -> Result<BTreeMap<String, Resolved>> {
        self.read(|c| {
            let mut out = BTreeMap::new();
            for n in lineage(c, id)? {
                let rows: Vec<(String, String)> = c.all(
                    "SELECT key, value FROM content_settings
                     WHERE node_id = ?1 AND value IS NOT NULL",
                    params![n],
                )?;
                for (key, value) in rows {
                    let from = n.clone();
                    out.entry(key).or_insert(Resolved { value, from });
                }
            }
            Ok(out)
        })
    }
}
