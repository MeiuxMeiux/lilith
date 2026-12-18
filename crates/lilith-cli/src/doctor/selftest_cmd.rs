//! Argument parsing and the entry point for `lilith doctor selftest` (schema doctor@3).

use super::{ctx, probe, result, selftest};
use crate::contract::{cmds::take_json, emit, Exit, Fail};
use std::path::PathBuf;
use std::process::ExitCode;

pub const USAGE: &str = "lilith doctor selftest [--config <lilith.toml>] [--json]";

/// `--config F` and (when `out_ok`) `--out D`; defaults ./lilith.toml and `.`.
pub fn parse(rest: &[String], out_ok: bool, usage: &str) -> Result<(PathBuf, PathBuf), Fail> {
    let (mut cfg, mut out) = (PathBuf::from("lilith.toml"), PathBuf::from("."));
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        let slot = match a.as_str() {
            "--config" => &mut cfg,
            "--out" if out_ok => &mut out,
            _ => return Err(Fail::new(Exit::Usage, format!("unexpected {a:?}")).instruct(usage)),
        };
        match it.next() {
            Some(v) => *slot = PathBuf::from(v),
            None => {
                return Err(Fail::new(Exit::Usage, format!("{a} needs a value")).instruct(usage))
            }
        }
    }
    Ok((cfg, out))
}

pub fn main(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let r = parse(&rest, false, USAGE).and_then(|(cfg, _)| {
        let repo = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let c = ctx(repo.clone(), &cfg);
        result(&selftest::run(&probe::Real { repo }, &c))
    });
    emit("doctor", json, r, super::human::print)
}
