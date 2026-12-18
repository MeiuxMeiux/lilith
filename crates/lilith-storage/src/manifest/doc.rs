//! The manifest object: a plain-text, line-based snapshot of one bucket's rows.
//!
//! ```text
//! lilith-manifest 1
//! bucket <name>
//! count <n>
//! <key>\t<class>\t<sha256>\t<size>      (n lines, sorted by key)
//! ```
//! Keys and classes cannot hold tabs or newlines (key grammar), so no escaping.

use super::{check_bucket, ManifestError, Result};
use crate::ObjectKey;

const MAGIC: &str = "lilith-manifest 1";

/// One object in a manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: ObjectKey,
    pub class: String,
    pub sha256: String,
    pub size: u64,
}

/// A bucket's manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub bucket: String,
    pub entries: Vec<Entry>,
}

impl Manifest {
    /// Where the manifest lives inside its bucket.
    pub fn object_key(bucket: &str) -> Result<ObjectKey> {
        check_bucket(bucket)?;
        Ok(ObjectKey::parse(&format!("manifest/{bucket}.lmf"))?)
    }

    /// Serialize; entries are written sorted by key so equal sets give equal bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut entries: Vec<&Entry> = self.entries.iter().collect();
        entries.sort_by(|a, b| a.key.cmp(&b.key));
        let mut s = format!("{MAGIC}\nbucket {}\ncount {}\n", self.bucket, entries.len());
        for e in entries {
            s.push_str(&format!(
                "{}\t{}\t{}\t{}\n",
                e.key, e.class, e.sha256, e.size
            ));
        }
        s.into_bytes()
    }

    /// Parse and validate a manifest written by [`Manifest::encode`].
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let bad = |why: &str| ManifestError::BadManifest(why.to_owned());
        let text = std::str::from_utf8(bytes).map_err(|_| bad("not utf-8"))?;
        let mut lines = text.lines();
        if lines.next() != Some(MAGIC) {
            return Err(bad("missing header"));
        }
        let field = |line: Option<&str>, name: &str| -> Result<String> {
            line.and_then(|l| l.strip_prefix(name))
                .and_then(|l| l.strip_prefix(' '))
                .map(str::to_owned)
                .ok_or_else(|| bad(name))
        };
        let bucket = field(lines.next(), "bucket")?;
        check_bucket(&bucket)?;
        let count: usize = field(lines.next(), "count")?
            .parse()
            .map_err(|_| bad("count"))?;
        let mut entries = Vec::with_capacity(count.min(1 << 16));
        for line in lines {
            let parts: Vec<&str> = line.split('\t').collect();
            let [key, class, sha, size] = parts[..] else {
                return Err(bad("entry needs 4 fields"));
            };
            if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(bad("sha256"));
            }
            entries.push(Entry {
                key: ObjectKey::parse(key)?,
                class: class.to_owned(),
                sha256: sha.to_owned(),
                size: size.parse().map_err(|_| bad("size"))?,
            });
        }
        if entries.len() != count {
            return Err(bad("count does not match entries"));
        }
        Ok(Self { bucket, entries })
    }
}
