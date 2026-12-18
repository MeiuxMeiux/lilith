//! Data-side checks: free disk, budget caps (read-only), data dir and vault.master modes.
//! Nothing here opens a file: modes come from stat, caps from the parsed lilith.toml.

use super::probe::Probe;
use super::{Check, Ctx};
use std::path::Path;

const MIN_FREE: u64 = 10 * 1024 * 1024 * 1024;

pub fn disk(p: &dyn Probe, ctx: &Ctx) -> Vec<Check> {
    let target = ctx.repo.join("target");
    let mut rows = vec![("disk.target", target.as_path())];
    if let Some(d) = &ctx.data_dir {
        rows.insert(0, ("disk.data", d.as_path()));
    }
    rows.into_iter()
        .map(|(id, path)| match p.free_bytes(path) {
            None => Check::warn(
                id,
                format!("cannot read free space for {}", path.display()),
                "check the path exists and `df` is on PATH",
            ),
            Some(b) if b < MIN_FREE => Check::warn(
                id,
                format!("{} GB free at {} (< 10 GB)", b >> 30, path.display()),
                "free disk space (cargo clean in old trees, prune old backups by hand)",
            ),
            Some(b) => Check::pass(id, format!("{} GB free at {}", b >> 30, path.display())),
        })
        .collect()
}

/// Caps as configured. A $0 cap is reported as info (paid calls refused), never raised.
pub fn budgets(ctx: &Ctx) -> Check {
    let id = "budgets";
    let Some(caps) = &ctx.budgets else {
        return Check::warn(
            id,
            "no lilith.toml: caps unknown (all paid calls default to $0)",
            "run inside a product repo, or pass --config <lilith.toml>",
        );
    };
    let parts: Vec<String> = caps
        .iter()
        .map(|(name, usd)| {
            if *usd == 0.0 {
                format!("{name} $0 (info: paid calls refused)")
            } else {
                format!("{name} ${usd}")
            }
        })
        .collect();
    Check::pass(
        id,
        format!(
            "caps read-only: {}; only the owner raises caps in the GUI",
            parts.join(", ")
        ),
    )
}

fn loose(mode: u32, allowed: u32) -> bool {
    mode & 0o777 & !allowed != 0
}

pub fn perms(p: &dyn Probe, ctx: &Ctx) -> Vec<Check> {
    let Some(dir) = &ctx.data_dir else {
        return Vec::new();
    };
    let dir_check = match p.mode(dir) {
        None => Check::warn(
            "perms.data_dir",
            format!("{} does not exist yet", dir.display()),
            "start lilithd once; it creates the data dir",
        ),
        Some(m) if loose(m, 0o700) => Check::fail(
            "perms.data_dir",
            format!("{} is {m:o}, want 700", dir.display()),
            format!("chmod 700 {}", dir.display()),
        ),
        Some(_) => Check::pass("perms.data_dir", format!("{} is 700", dir.display())),
    };
    vec![dir_check, master(p, &dir.join("vault.master"))]
}

/// stat only: the key file's bytes are never read.
fn master(p: &dyn Probe, path: &Path) -> Check {
    let id = "perms.vault_master";
    match p.mode(path) {
        None => Check::pass(id, "no vault.master yet (created 0600 on first vault use)"),
        Some(m) if loose(m, 0o600) => Check::fail(
            id,
            format!("vault.master is {m:o}, want 600"),
            format!("chmod 600 {}", path.display()),
        ),
        Some(_) => Check::pass(id, "vault.master is 600"),
    }
}
