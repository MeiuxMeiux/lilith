//! `--write`: the register record lands INSIDE the product repo only
//! (`ops/register/<domain>.toml`, create-only). Nothing outside the repo is ever written;
//! DNS, the box and the registrar stay in the owner box.

use crate::contract::{Exit, Fail};
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn write(repo: &Path, domain: &str, data: &Value) -> Result<PathBuf, Fail> {
    if !repo.join("lilith.toml").is_file() {
        return Err(Fail::new(
            Exit::Guard,
            format!("{} has no lilith.toml: not a product repo", repo.display()),
        )
        .instruct("run from the product repo or pass --dir"));
    }
    let mut rec = data.clone();
    if let Some(m) = rec.as_object_mut() {
        m.remove("owner_box");
        m.remove("written");
        m.retain(|_, v| !v.is_null());
    }
    let body = toml::to_string_pretty(&rec)
        .map_err(|e| Fail::new(Exit::Internal, format!("record: {e}")))?;
    let dir = repo.join("ops").join("register");
    std::fs::create_dir_all(&dir)
        .map_err(|e| Fail::new(Exit::Internal, format!("{}: {e}", dir.display())))?;
    let p = dir.join(format!("{domain}.toml"));
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&p)
        .map_err(|e| {
            let exit = if e.kind() == std::io::ErrorKind::AlreadyExists {
                Exit::Conflict
            } else {
                Exit::Internal
            };
            Fail::new(exit, format!("{}: {e}", p.display()))
                .instruct("the record exists; edit it by hand")
        })?;
    f.write_all(
        format!("# lilith register record (W8-03); the owner box does the outside steps\n{body}")
            .as_bytes(),
    )
    .map_err(|e| Fail::new(Exit::Internal, format!("{}: {e}", p.display())))?;
    Ok(p)
}
