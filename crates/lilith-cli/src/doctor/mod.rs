//! `lilith doctor` (card B10-10): each check is `{id, status: pass|warn|fail, detail,
//! fix}`. Any fail exits 5 (guard) with the full list as `data`; warns still exit 0.
//! Read-only: it stats, runs `--version` probes and parses lilith.toml; it never writes,
//! never raises a cap and never reads vault.master.

mod bundle;
mod bundle_cmd;
mod bundle_files;
mod checks;
mod data;
#[cfg(test)]
mod fake;
mod host;
mod human;
mod link;
pub mod probe;
mod prod;
mod prod_cmd;
mod prod_facts;
mod product;
mod redact;
mod selftest;
mod selftest_cmd;
mod selftest_db;
#[cfg(test)]
mod tests;
pub(crate) mod web;

use crate::contract::{cmds::take_json, emit, spec::Cmd, Exit, Fail};
pub use product::{ctx, product_config};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::ExitCode;

pub const CMD: Cmd = Cmd {
    id: "doctor",
    path: &["doctor"],
    version: 3,
    summary: "check toolchain, libs, targets, disk, budgets and perms; print fixes",
    args: &[],
    flags: &[
        (
            "--config",
            "path",
            "product lilith.toml (default: ./lilith.toml)",
        ),
        crate::contract::spec::JSON,
    ],
    exits: &[Exit::Ok, Exit::Usage, Exit::Guard],
};

#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub id: String,
    pub status: &'static str,
    pub detail: String,
    pub fix: Option<String>,
}

impl Check {
    fn mk(id: &str, status: &'static str, detail: String, fix: Option<String>) -> Self {
        Check {
            id: id.into(),
            status,
            detail,
            fix,
        }
    }
    pub fn pass(id: &str, detail: impl Into<String>) -> Self {
        Self::mk(id, "pass", detail.into(), None)
    }
    pub fn warn(id: &str, detail: impl Into<String>, fix: impl Into<String>) -> Self {
        Self::mk(id, "warn", detail.into(), Some(fix.into()))
    }
    pub fn fail(id: &str, detail: impl Into<String>, fix: impl Into<String>) -> Self {
        Self::mk(id, "fail", detail.into(), Some(fix.into()))
    }
}

/// What doctor knows about the product, parsed before any probing.
#[derive(Debug, Default)]
pub struct Ctx {
    pub repo: PathBuf,
    pub data_dir: Option<PathBuf>,
    pub targets: Vec<String>,
    pub budgets: Option<Vec<(&'static str, f64)>>,
    pub config: Option<Check>,
}

pub fn run(p: &dyn probe::Probe, ctx: &Ctx) -> Vec<Check> {
    let mut out: Vec<Check> = ctx.config.iter().cloned().collect();
    if ctx.config.as_ref().is_some_and(|c| c.status == "pass") {
        out.extend(link::check(&ctx.repo));
    }
    out.push(checks::toolchain(p));
    out.extend(checks::tools(p));
    out.extend(checks::desktop_libs(p, ctx));
    out.push(checks::targets(p, ctx));
    out.extend(data::disk(p, ctx));
    out.extend(host::host_c(p));
    out.push(data::budgets(ctx));
    out.extend(data::perms(p, ctx));
    out
}

/// The command result for `checks`: ok, or guard (exit 5) carrying the same data.
pub fn result(checks: &[Check]) -> Result<Value, Fail> {
    let count = |s: &str| checks.iter().filter(|c| c.status == s).count();
    let rows: Vec<Value> = checks
        .iter()
        .map(|c| json!({"id": c.id, "status": c.status, "detail": c.detail, "fix": c.fix}))
        .collect();
    let data = json!({"checks": rows, "summary": {"pass": count("pass"), "warn": count("warn"), "fail": count("fail")}});
    match count("fail") {
        0 => Ok(data),
        n => Err(Fail::new(Exit::Guard, format!("{n} check(s) failed"))
            .instruct("run each fail's fix line, then lilith doctor again")
            .with_data(data)),
    }
}

pub fn main(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("web") => return web::main(&args[1..]),
        Some("selftest") => return selftest_cmd::main(&args[1..]),
        Some("bundle") => return bundle_cmd::main(&args[1..]),
        Some("prod") => return prod_cmd::main(&args[1..]),
        _ => {}
    }
    let (json, rest) = take_json(args);
    let cfg = match rest.as_slice() {
        [] => Some(PathBuf::from("lilith.toml")),
        [f, p] if f == "--config" => Some(PathBuf::from(p)),
        _ => None,
    };
    let r = match cfg {
        None => Err(Fail::new(Exit::Usage, format!("unexpected {rest:?}"))
            .instruct("lilith doctor [--config <lilith.toml>] [--json]")),
        Some(cfg) => {
            let repo = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            let c = ctx(repo.clone(), &cfg);
            result(&run(&probe::Real { repo }, &c))
        }
    };
    emit("doctor", json, r, human::print)
}
