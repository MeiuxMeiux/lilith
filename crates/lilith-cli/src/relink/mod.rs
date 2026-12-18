//! `lilith relink` (REL-14): switch a generated product between path mode (a lilith
//! checkout) and git mode (`git` + `tag`). Rewrites only the lilith dependencies of the
//! product's manifests; Cargo.lock re-resolves on the next cargo build (never deleted).

pub mod scan;

use crate::contract::{cmds::take_json, emit, spec::Cmd, Exit, Fail};
use crate::new::link::{self, Link};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str =
    "lilith relink (--lilith-path <checkout> | --lilith-git <url> --lilith-tag <tag>) [--dir <product>] [--json]";

pub const CMD: Cmd = Cmd {
    id: "relink",
    path: &["relink"],
    version: 1,
    summary: "switch a product's lilith deps between a checkout path and a git tag",
    args: &[],
    flags: &[
        ("--dir", "path", "product root (default: .)"),
        JSON_FLAG,
        (
            "--lilith-git",
            "string",
            "git URL (https, ssh or file) of lilith",
        ),
        ("--lilith-path", "path", "a lilith checkout"),
        ("--lilith-tag", "string", "tag to pin with --lilith-git"),
    ],
    exits: &[Exit::Ok, Exit::Usage, Exit::Internal],
};
const JSON_FLAG: crate::contract::spec::Flag = crate::contract::spec::JSON;

fn usage(msg: impl Into<String>) -> Fail {
    Fail::new(Exit::Usage, msg).instruct(USAGE)
}

/// (product dir, link) from the flags; every flag takes one value.
fn parse(rest: &[String]) -> Result<(PathBuf, Link), Fail> {
    let (mut dir, mut flags) = (None, Vec::new());
    let mut it = rest.iter();
    while let Some(f) = it.next() {
        let v = it
            .next()
            .ok_or_else(|| usage(format!("{f} needs a value")))?;
        match f.as_str() {
            "--dir" if dir.is_none() => dir = Some(PathBuf::from(v)),
            "--lilith-path" | "--lilith-git" | "--lilith-tag" => flags.push((f.clone(), v.clone())),
            _ => return Err(usage(format!("unexpected {f:?}"))),
        }
    }
    if flags.is_empty() {
        return Err(usage(
            "name the new link: --lilith-path or --lilith-git + --lilith-tag",
        ));
    }
    let link = link::resolve(flags).map_err(usage)?;
    Ok((dir.unwrap_or_else(|| PathBuf::from(".")), link))
}

pub fn describe(l: &Link) -> (&'static str, String) {
    match l {
        Link::Path(p) => ("path", p.display().to_string()),
        Link::Git { url, tag } => ("git", format!("{url} @ {tag}")),
    }
}

fn run(dir: &Path, to: &Link) -> Result<Value, Fail> {
    if scan::scan(dir).is_empty() {
        return Err(usage(format!(
            "{}: no lilith dependency in any Cargo.toml (run in a product repo, or pass --dir)",
            dir.display()
        )));
    }
    let (changed, deps) = scan::rewrite(dir, to).map_err(|e| Fail::new(Exit::Internal, e))?;
    let rel = |p: &PathBuf| p.strip_prefix(dir).unwrap_or(p).display().to_string();
    let (mode, source) = describe(to);
    Ok(json!({
        "mode": mode,
        "source": source,
        "deps": deps,
        "changed": changed.iter().map(rel).collect::<Vec<_>>(),
        "lock": "Cargo.lock re-resolves on the next cargo build",
    }))
}

fn print(d: &Value) {
    let n = d["changed"].as_array().map_or(0, Vec::len);
    println!(
        "relinked {} lilith deps to {} mode: {} ({n} manifests changed)",
        d["deps"],
        d["mode"].as_str().unwrap_or(""),
        d["source"].as_str().unwrap_or("")
    );
    for c in d["changed"].as_array().into_iter().flatten() {
        println!("  {}", c.as_str().unwrap_or(""));
    }
}

pub fn main(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let r = parse(&rest).and_then(|(dir, to)| run(&dir, &to));
    emit("relink", json, r, print)
}
