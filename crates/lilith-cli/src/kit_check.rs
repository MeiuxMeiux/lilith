//! `lilith kit check [dir]` (DS-56): every `{{fill:<field>}}` placeholder still in a product
//! dir, one row per field with each `file:line` it sits on, so the operator knows what is
//! left. Exit 0 when none remain, 3 (needs human) when some do. Output follows
//! `crate::contract`. Reads text files only; skips .git, target and node_modules.

use crate::contract::cmds::take_json;
use crate::contract::spec::{Cmd, JSON};
use crate::contract::{emit, Exit, Fail};
use crate::new::kit_brief::MARKER;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub const USAGE: &str = "usage: lilith kit check [dir] [--json]";

pub const CHECK: Cmd = Cmd {
    id: "kit-check",
    path: &["kit", "check"],
    version: 1,
    summary: "list every {{fill:<field>}} placeholder still unfilled in a product dir",
    args: &[("dir", "path", false)],
    flags: &[JSON],
    exits: &[Exit::Ok, Exit::Usage, Exit::NeedsHuman, Exit::Internal],
};

/// The fields of every marker in `text`, with 1-based line numbers, in order.
pub fn scan(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let mut rest = line;
        while let Some(at) = rest.find(MARKER) {
            rest = &rest[at + MARKER.len()..];
            let end = rest.find("}}").unwrap_or(rest.len());
            out.push((i + 1, rest[..end].to_string()));
            rest = &rest[end..];
        }
    }
    out
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut ents: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    ents.sort_by_key(|e| e.file_name());
    for e in ents {
        let (p, ty) = (e.path(), e.file_type()?);
        let skip = matches!(
            e.file_name().to_str(),
            Some(".git" | "target" | "node_modules")
        );
        if ty.is_dir() && !skip {
            walk(root, &p, out)?;
        } else if ty.is_file() {
            out.push(p.strip_prefix(root).unwrap_or(&p).to_path_buf());
        }
    }
    Ok(())
}

/// Field -> every `file:line` holding its marker, under `root`.
pub fn unfilled(root: &Path) -> std::io::Result<BTreeMap<String, Vec<String>>> {
    let mut files = Vec::new();
    walk(root, root, &mut files)?;
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for f in files {
        let Ok(text) = std::fs::read_to_string(root.join(&f)) else {
            continue; // not UTF-8 text
        };
        for (line, field) in scan(&text) {
            let at = format!("{}:{line}", f.display());
            out.entry(field).or_default().push(at);
        }
    }
    Ok(out)
}

fn run(rest: &[String]) -> Result<Value, Fail> {
    let usage = |m: String| Fail::new(Exit::Usage, m).instruct(USAGE);
    let dir = match rest {
        [sub] if sub == "check" => ".".to_string(),
        [sub, d] if sub == "check" && !d.starts_with('-') => d.clone(),
        _ => return Err(usage("expected: kit check [dir]".into())),
    };
    let root = Path::new(&dir);
    if !root.is_dir() {
        return Err(usage(format!("{dir}: not a directory")));
    }
    let map = unfilled(root).map_err(|e| Fail::new(Exit::Internal, format!("{dir}: {e}")))?;
    let fields: Vec<Value> = map
        .iter()
        .map(|(f, at)| json!({"field": f, "at": at}))
        .collect();
    let data = json!({"dir": dir, "unfilled": map.len(), "fields": fields});
    match map.len() {
        0 => Ok(data),
        n => Err(
            Fail::new(Exit::NeedsHuman, format!("{n} field(s) still unfilled"))
                .instruct("fill them in the brief and re-run lilith new, or edit the files listed")
                .with_data(data),
        ),
    }
}

fn print_text(d: &Value) {
    for f in d["fields"].as_array().into_iter().flatten() {
        let at: Vec<&str> = f["at"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        println!(
            "unfilled  {:14} {}",
            f["field"].as_str().unwrap_or(""),
            at.join(", ")
        );
    }
    if d["unfilled"] == 0 {
        println!(
            "filled: no placeholders left in {}",
            d["dir"].as_str().unwrap_or("")
        );
    }
}

/// `args` are the words after `lilith kit`.
pub fn main(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    emit("kit-check", json, run(&rest), print_text)
}
