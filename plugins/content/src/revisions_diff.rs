//! Deterministic block-level diff between two revisions: LCS over canonical JSON
//! (object keys sorted), ties broken removals-first so output never varies.

use serde_json::Value;

use crate::revisions::{RevError, Revisions};

/// One line of a diff, holding a block's canonical JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Same(String),
    Removed(String),
    Added(String),
}

/// Canonical JSON: object keys sorted at every level, no whitespace.
pub fn canonical(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys
                .iter()
                .map(|k| format!("{}:{}", Value::String((*k).clone()), canonical(&m[*k])))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Array(a) => {
            let parts: Vec<String> = a.iter().map(canonical).collect();
            format!("[{}]", parts.join(","))
        }
        other => other.to_string(),
    }
}

/// Block-level changes turning `a` into `b`.
pub fn diff(a: &[Value], b: &[Value]) -> Vec<Change> {
    let (a, b): (Vec<String>, Vec<String>) = (
        a.iter().map(canonical).collect(),
        b.iter().map(canonical).collect(),
    );
    let (n, m) = (a.len(), b.len());
    // lcs[i][j] = LCS length of a[i..] and b[j..].
    let mut lcs = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if a[i] == b[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::with_capacity(n + m));
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            out.push(Change::Same(a[i].clone()));
            (i, j) = (i + 1, j + 1);
        } else if i < n && (j == m || lcs[i + 1][j] >= lcs[i][j + 1]) {
            out.push(Change::Removed(a[i].clone()));
            i += 1;
        } else {
            out.push(Change::Added(b[j].clone()));
            j += 1;
        }
    }
    out
}

/// Text form: one line per block, prefixed `"  "`, `"- "` or `"+ "`.
pub fn unified(changes: &[Change]) -> String {
    changes
        .iter()
        .map(|c| match c {
            Change::Same(s) => format!("  {s}\n"),
            Change::Removed(s) => format!("- {s}\n"),
            Change::Added(s) => format!("+ {s}\n"),
        })
        .collect()
}

impl Revisions {
    /// Diff revision `from` against `to` of `node`, as [`unified`] text.
    pub fn diff(&self, node: &str, from: i64, to: i64) -> Result<String, RevError> {
        let (a, b) = (self.get(node, from)?, self.get(node, to)?);
        Ok(unified(&diff(&a.blocks, &b.blocks)))
    }
}
