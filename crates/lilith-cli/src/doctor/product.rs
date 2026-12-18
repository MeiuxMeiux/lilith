//! Product config for doctor (and dev): parsed from lilith.toml without touching the
//! data dir. Read-only.

use super::{Check, Ctx};
use lilith_kernel::config;
use std::path::{Path, PathBuf};

/// Parse `path` (absent = `Ok(None)`); a relative `data_dir` resolves beside the file.
pub fn product_config(path: &Path) -> Result<Option<config::Loaded>, String> {
    let path = std::path::absolute(path).map_err(|e| e.to_string())?;
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let base = path.parent().unwrap_or(Path::new("."));
    config::from_str(&text, base)
        .map(Some)
        .map_err(|e| e.to_string())
}

pub fn ctx(repo: PathBuf, cfg: &Path) -> Ctx {
    let mut c = Ctx {
        repo,
        ..Ctx::default()
    };
    match product_config(cfg) {
        Ok(Some(l)) => {
            let b = l.config.budgets;
            c.budgets = Some(vec![
                ("art", b.art_usd),
                ("mail", b.mail_usd),
                ("ci", b.ci_usd),
                ("bucket", b.bucket_usd),
            ]);
            c.targets = l.config.targets;
            c.data_dir = Some(l.data.root().to_path_buf());
            c.config = Some(Check::pass("config", format!("{} parsed", cfg.display())));
        }
        Ok(None) => {
            c.config = Some(Check::warn(
                "config",
                format!("{} not found: product checks skipped", cfg.display()),
                "run inside a product repo, or pass --config <lilith.toml>",
            ))
        }
        Err(e) => {
            c.config = Some(Check::fail(
                "config",
                e,
                "fix lilith.toml (secrets go in the GUI vault, never the file)",
            ))
        }
    }
    c
}
