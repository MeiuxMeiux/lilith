//! Shared helpers for `lilith new` tests: run the real binary, temp dirs only.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::SystemTime;

pub fn lilith(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(args)
        .output()
        .expect("run lilith")
}

/// `lilith new nocturne --dir <dir> --json --no-git <extra..>`: (exit, envelope data)
pub fn new_json(dir: &Path, extra: &[&str]) -> (i32, serde_json::Value) {
    let d = dir.to_str().expect("utf8 temp path");
    let mut args = vec!["new", "nocturne", "--dir", d, "--json", "--no-git"];
    args.extend_from_slice(extra);
    let out = lilith(&args);
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).unwrap_or(serde_json::Value::Null);
    let data = v.get("data").cloned().unwrap_or(v);
    (out.status.code().unwrap_or(-1), data)
}

pub fn names(v: &serde_json::Value, key: &str) -> Vec<String> {
    v[key]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// Every file under `root` (skipping .git and target), relative path order.
pub fn files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).expect("read_dir").flatten() {
            let p = e.path();
            let n = e.file_name();
            if n == ".git" || n == "target" {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// path -> (mtime, content hash, len)
pub fn snapshot(root: &Path) -> BTreeMap<PathBuf, (SystemTime, u64, usize)> {
    files(root)
        .into_iter()
        .map(|p| {
            let bytes = std::fs::read(&p).expect("read");
            let mtime = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .expect("mtime");
            let mut h = DefaultHasher::new();
            bytes.hash(&mut h);
            (p, (mtime, h.finish(), bytes.len()))
        })
        .collect()
}
