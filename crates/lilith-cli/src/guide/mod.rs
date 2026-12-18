//! `lilith guide lint|build` (card W6-08, Thoth): picture guides from one source
//! (`docs/guide/*.md` + `docs/guide/shots/`) for the web guide and the in-app Help reader.
//! Lint fails on a missing or unused picture and on demo mode in production.

mod build;
mod demo;
mod lint;
mod parse;

use crate::contract::spec::{Cmd, JSON};
use crate::contract::{cmds::take_json, emit, Exit, Fail};
use crate::doctor::{self, Check};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const DIR: crate::contract::spec::Flag = ("--dir", "path", "product repo (default .)");

pub const LINT: Cmd = Cmd {
    id: "guide-lint",
    path: &["guide", "lint"],
    version: 1,
    summary: "picture guide lint: missing/unused pictures, alt text, titles, demo mode off in prod",
    args: &[],
    flags: &[DIR, JSON],
    exits: &[Exit::Ok, Exit::Usage, Exit::Guard],
};

pub const BUILD: Cmd = Cmd {
    id: "guide-build",
    path: &["guide", "build"],
    version: 1,
    summary: "lint, then write help.json + the static Help reader into --out",
    args: &[],
    flags: &[
        DIR,
        JSON,
        ("--out", "path", "output dir (default <dir>/target/guide)"),
    ],
    exits: &[Exit::Ok, Exit::Usage, Exit::Guard, Exit::Internal],
};

const USAGE: &str = "lilith guide lint|build [--dir D] [--out O] [--json]";

pub fn main(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let verb = rest.first().cloned().unwrap_or_default();
    let r = parse_flags(rest.get(1..).unwrap_or_default(), verb == "build");
    let (id, r) = match verb.as_str() {
        "lint" => (
            "guide-lint",
            r.and_then(|(d, _)| doctor::result(&checks(&d))),
        ),
        "build" => ("guide-build", r.and_then(|(d, o)| build_cmd(&d, &o))),
        _ => (
            "help",
            Err(Fail::new(Exit::Usage, format!("unknown guide verb {verb:?}")).instruct(USAGE)),
        ),
    };
    emit(id, json, r, |d| println!("{d}"))
}

fn parse_flags(rest: &[String], out_ok: bool) -> Result<(PathBuf, PathBuf), Fail> {
    let (mut dir, mut out) = (PathBuf::from("."), None);
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match (a.as_str(), it.next()) {
            ("--dir", Some(v)) => dir = PathBuf::from(v),
            ("--out", Some(v)) if out_ok => out = Some(PathBuf::from(v)),
            _ => return Err(Fail::new(Exit::Usage, format!("unexpected {a:?}")).instruct(USAGE)),
        }
    }
    let out = out.unwrap_or_else(|| dir.join("target").join("guide"));
    Ok((dir, out))
}

pub fn checks(repo: &Path) -> Vec<Check> {
    let mut c = lint::run(&repo.join("docs").join("guide"));
    c.push(demo::check(repo));
    c
}

fn build_cmd(repo: &Path, out: &Path) -> Result<Value, Fail> {
    let c = checks(repo);
    let lint = doctor::result(&c)?;
    let wrote = build::build(&repo.join("docs").join("guide"), out)
        .map_err(|e| Fail::new(Exit::Internal, format!("{}: {e}", out.display())))?;
    Ok(json!({"out": out.display().to_string(), "wrote": wrote, "lint": lint["summary"]}))
}
