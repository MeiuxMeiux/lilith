//! `lilith dev` (card B10-10a): lilithd + the admin UI vite watcher on a DEV data dir
//! (default `<repo>/.lilith-dev/`). Refuses (exit 5) a dir holding `.lilith-production`
//! or overlapping the configured production data dir. Creates only the dev dir itself
//! (its parent must exist), a dev lilith.toml (if absent) and vite output inside it.
//! The desktop window waits for card B10-03.

pub mod guard;
mod run;
mod setup;

use crate::contract::{cmds::take_json, emit, spec::Cmd, Exit, Fail};
use crate::doctor::product_config;
use serde_json::{json, Value};
use setup::{prepare, s, specs};
use std::path::PathBuf;
use std::process::ExitCode;

pub const CMD: Cmd = Cmd {
    id: "dev",
    path: &["dev"],
    version: 1,
    summary: "run lilithd + the UI watcher on a dev data dir; never production",
    args: &[],
    flags: &[
        (
            "--config",
            "path",
            "product lilith.toml naming the production data dir",
        ),
        ("--dir", "path", "dev data dir (default: ./.lilith-dev)"),
        (
            "--dry-run",
            "bool",
            "print the plan; create and start nothing",
        ),
        crate::contract::spec::JSON,
    ],
    exits: &[Exit::Ok, Exit::Usage, Exit::Guard, Exit::Internal],
};

pub const DESKTOP: &str = "desktop window: needs B10-03";
const USAGE: &str = "lilith dev [--dir <dir>] [--config <lilith.toml>] [--dry-run] [--json]";

#[derive(Debug, Default)]
struct Opts {
    dir: Option<PathBuf>,
    config: Option<PathBuf>,
    dry_run: bool,
}

fn parse(rest: &[String]) -> Result<Opts, Fail> {
    let mut o = Opts::default();
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match (a.as_str(), it.as_slice().first()) {
            ("--dry-run", _) => o.dry_run = true,
            ("--dir", Some(_)) => o.dir = it.next().map(PathBuf::from),
            ("--config", Some(_)) => o.config = it.next().map(PathBuf::from),
            _ => return Err(Fail::new(Exit::Usage, format!("unexpected {a:?}")).instruct(USAGE)),
        }
    }
    Ok(o)
}

fn dev(o: Opts) -> Result<Value, Fail> {
    let repo = std::env::current_dir().map_err(|e| Fail::new(Exit::Internal, e.to_string()))?;
    let product = o.config.unwrap_or_else(|| repo.join("lilith.toml"));
    let d = guard::normalize(&o.dir.unwrap_or_else(|| repo.join(".lilith-dev")));
    let prod = product_config(&product).map_err(|e| {
        Fail::new(
            Exit::Guard,
            format!(
                "cannot read {}: production data dir unknown ({e})",
                s(&product)
            ),
        )
        .instruct(
            "fix lilith.toml or pass --config; dev refuses when it cannot rule out production",
        )
    })?;
    guard::check(&d, prod.as_ref().map(|l| l.data.root()))?;
    let specs = specs(&d);
    let mut data = json!({
        "dir": s(&d),
        "dry_run": o.dry_run,
        "plan": specs.iter().map(|(n, a)| json!({"name": n, "argv": a})).collect::<Vec<_>>(),
        "desktop": DESKTOP,
    });
    if o.dry_run {
        return Ok(data);
    }
    prepare(&d, &product)?;
    eprintln!("lilith dev: {} on {} (Ctrl-C stops)", DESKTOP, s(&d));
    let out = run::supervise(&specs)?;
    data["run"] = out;
    Ok(data)
}

pub fn main(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let r = parse(&rest).and_then(dev);
    emit("dev", json, r, |d| {
        println!("dev dir: {}", d["dir"].as_str().unwrap_or(""));
        for p in d["plan"].as_array().into_iter().flatten() {
            let argv: Vec<&str> = p["argv"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            println!("{}: {}", p["name"].as_str().unwrap_or(""), argv.join(" "));
        }
        println!("{}", d["desktop"].as_str().unwrap_or(""));
    })
}
