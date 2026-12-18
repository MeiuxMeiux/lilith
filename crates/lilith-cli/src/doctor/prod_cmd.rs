//! `lilith doctor prod` entry (REL-17): parse args, gather, print. Rows live in prod.rs.

use super::prod::checks;
use super::{data, human, probe, prod_facts, product_config, result, Ctx};
use crate::contract::{cmds::take_json, emit, Exit, Fail};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The full prod list for one instance config.
pub fn run(cfg: &Path, env: impl Iterator<Item = String>) -> Result<Value, Fail> {
    let usage = |m: String| {
        Fail::new(Exit::Usage, m).instruct("lilith doctor prod [--config <lilith.toml>] [--json]")
    };
    let loaded = product_config(cfg)
        .map_err(|e| usage(format!("{}: {e}", cfg.display())))?
        .ok_or_else(|| usage(format!("{} not found", cfg.display())))?;
    let repo = std::path::absolute(cfg)
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let ctx = Ctx {
        repo: repo.clone(),
        data_dir: Some(loaded.data.root().to_path_buf()),
        ..Ctx::default()
    };
    let p = probe::Real { repo: repo.clone() };
    let mut rows = data::perms(&p, &ctx);
    rows.extend(
        data::disk(&p, &ctx)
            .into_iter()
            .filter(|c| c.id == "disk.data"),
    );
    rows.extend(checks(&prod_facts::gather(&loaded, &repo, env)));
    result(&rows)
}

pub fn main(args: &[String]) -> ExitCode {
    let (json, rest) = take_json(args);
    let r = match rest.as_slice() {
        [] => run(
            &PathBuf::from("lilith.toml"),
            std::env::vars_os().map(|(k, _)| k.to_string_lossy().into_owned()),
        ),
        [f, p] if f == "--config" => run(
            &PathBuf::from(p),
            std::env::vars_os().map(|(k, _)| k.to_string_lossy().into_owned()),
        ),
        _ => Err(Fail::new(Exit::Usage, format!("unexpected {rest:?}"))
            .instruct("lilith doctor prod [--config <lilith.toml>] [--json]")),
    };
    emit("doctor", json, r, human::print)
}
