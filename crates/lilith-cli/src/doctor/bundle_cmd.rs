//! Entry point for `lilith doctor bundle` (schema doctor@3): runs doctor, writes one NEW
//! archive, and answers with a `bundle` check row plus `path` and `members`. The doctor
//! rows themselves go inside the archive, so a failing check never blocks the bundle.

use super::bundle_files::{Gate, Real};
use super::selftest_cmd::parse;
use super::{bundle, ctx, probe, result, Check};
use crate::contract::{cmds::take_json, emit, Exit, Fail};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::ExitCode;

pub const USAGE: &str = "lilith doctor bundle [--config <lilith.toml>] [--out <dir>] [--json]";

fn build(cfg: PathBuf, out: PathBuf) -> Result<Value, Fail> {
    if !out.is_dir() {
        return Err(
            Fail::new(Exit::Usage, format!("{} is not a directory", out.display())).instruct(USAGE),
        );
    }
    let repo = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let cfg = std::path::absolute(&cfg).unwrap_or(cfg);
    let mut c = ctx(repo.clone(), &cfg);
    let p = probe::Real { repo };
    let checks = super::run(&p, &c);
    let mut gate = Gate {
        files: &Real,
        config: cfg,
        logs: PathBuf::new(),
    };
    // A config the kernel refused (say, a secret key in it) still names its data dir.
    if c.data_dir.is_none() {
        c.data_dir = gate
            .read(&gate.config)
            .and_then(|t| bundle::data_dir(&t, &gate.config));
    }
    if let Some(d) = &c.data_dir {
        gate.logs = lilith_kernel::config::DataDir::new(d.as_path()).logs();
    }
    let members = bundle::members(&p, &gate, &c, &checks);
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let path = bundle::write(&out, secs, &members)
        .map_err(|e| Fail::new(Exit::Internal, format!("bundle not written: {e}")))?;
    let row = Check::pass("bundle", format!("wrote {}", path.display()));
    let mut data = result(&[row])?;
    data["path"] = json!(path.display().to_string());
    data["members"] = json!(members.iter().map(|m| m.0.clone()).collect::<Vec<_>>());
    Ok(data)
}

pub fn main(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let r = parse(&rest, true, USAGE).and_then(|(cfg, out)| build(cfg, out));
    emit("doctor", json, r, |d| {
        super::human::print(d);
        println!("{}", d["path"].as_str().unwrap_or(""));
    })
}
