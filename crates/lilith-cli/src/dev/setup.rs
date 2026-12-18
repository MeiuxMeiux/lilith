//! Dev dir setup: the child commands and the dev lilith.toml. Writes only inside the
//! dev dir, never over an existing file.

use super::{run, USAGE};
use crate::contract::{Exit, Fail};
use std::path::Path;

pub(super) fn s(p: &Path) -> String {
    p.display().to_string()
}

/// The children to start for dev dir `d` (lilith repo layout).
pub(super) fn specs(d: &Path) -> Vec<run::Spec> {
    let (cfg, ui) = (s(&d.join("lilith.toml")), s(&d.join("ui-dist")));
    let v = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut server = v(&["cargo", "run", "-q", "-p", "lilithd", "--", "--config"]);
    server.extend([cfg, "--ui".into(), ui.clone()]);
    let mut watcher = v(&[
        "pnpm",
        "-C",
        "ui/admin/shell",
        "exec",
        "vite",
        "build",
        "--watch",
    ]);
    watcher.extend(["--outDir".into(), ui, "--emptyOutDir".into()]);
    vec![("server", server), ("ui", watcher)]
}

/// The dev lilith.toml: the product config with `data_dir = "."`, or a minimal one.
fn dev_config(product: &Path) -> Result<String, Fail> {
    let mut t: toml::Table = match std::fs::read_to_string(product) {
        Ok(text) => text
            .parse()
            .map_err(|e| Fail::new(Exit::Usage, format!("{}: {e}", s(product))))?,
        Err(_) => toml::Table::from_iter([("name".to_string(), "dev".into())]),
    };
    t.insert("data_dir".into(), ".".into());
    toml::to_string(&t).map_err(|e| Fail::new(Exit::Internal, e.to_string()))
}

/// Create the dev dir (never its parents) and its lilith.toml (never overwritten).
pub(super) fn prepare(d: &Path, product: &Path) -> Result<(), Fail> {
    let io = |e: std::io::Error| Fail::new(Exit::Internal, format!("{}: {e}", s(d)));
    if !d.exists() {
        if !d.parent().is_some_and(Path::is_dir) {
            return Err(
                Fail::new(Exit::Usage, format!("parent of {} does not exist", s(d)))
                    .instruct(USAGE),
            );
        }
        std::fs::create_dir(d).map_err(io)?;
    }
    let cfg = d.join("lilith.toml");
    if !cfg.exists() {
        use std::io::Write;
        let text = dev_config(product)?;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&cfg)
            .map_err(io)?;
        f.write_all(text.as_bytes()).map_err(io)?;
    }
    Ok(())
}
