//! `deploy ship` and `deploy back`: a new release dir (create-only), an atomic switch, the
//! restart hook, then health; unhealthy switches back by itself. Nothing is ever deleted.

use super::layout::{self, io};
use super::preflight::{self, real_owner};
use crate::contract::{Exit, Fail};
use crate::doctor;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::Command;

/// Run a hook with `sh -c` in the live release; Ok(true) on exit 0.
pub fn hook(root: &Path, cmd: &str) -> Result<bool, Fail> {
    let cwd = root.join("current");
    let cwd = if cwd.is_dir() {
        cwd
    } else {
        root.to_path_buf()
    };
    Command::new("sh")
        .args(["-c", cmd])
        .current_dir(&cwd)
        .env("LILITH_DEPLOY_ROOT", root)
        .status()
        .map(|s| s.success())
        .map_err(|e| Fail::new(Exit::Internal, format!("hook {cmd:?}: {e}")))
}

fn restart(root: &Path, cmd: Option<&str>) -> Result<(), Fail> {
    match cmd {
        Some(c) if !hook(root, c)? => {
            Err(Fail::new(Exit::Guard, format!("restart hook {c:?} failed")))
        }
        _ => Ok(()),
    }
}

pub fn ship(
    root: &Path,
    bin: &Path,
    uid: u32,
    health: Option<&str>,
    rs: Option<&str>,
) -> Result<Value, Fail> {
    let checks = preflight::run(root, Some(bin), uid, &real_owner);
    if checks.iter().any(|c| c.status == "fail") {
        return doctor::result(&checks).map(|_| Value::Null);
    }
    let sha = layout::sha256(bin).map_err(|e| io("hash", bin, e))?;
    let before = layout::current(root);
    if let Some((_, live)) = before.as_deref().and_then(|id| layout::binary(root, id)) {
        if live == sha {
            return Err(Fail::new(Exit::Conflict, "that binary is already live")
                .with_data(json!({"live": before, "sha256": sha})));
        }
    }
    let name = bin
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "app".into());
    let now = layout::now_ms();
    let id = format!("{now}-{}", &sha[..12]);
    let dir = layout::release_dir(root, &id);
    fs::create_dir_all(root.join("releases")).map_err(|e| io("mkdir", root, e))?;
    fs::create_dir(&dir).map_err(|e| io("create", &dir, e))?;
    let dest = dir.join(&name);
    fs::copy(bin, &dest).map_err(|e| io("copy", &dest, e))?;
    let got = layout::sha256(&dest).map_err(|e| io("hash", &dest, e))?;
    if got != sha {
        return Err(Fail::new(
            Exit::Internal,
            format!("copy of {} changed in flight", bin.display()),
        ));
    }
    let m = serde_json::to_string_pretty(&layout::manifest_json(&name, &sha, bin, now))
        .unwrap_or_default();
    let mp = dir.join("manifest.json");
    fs::write(&mp, m).map_err(|e| io("write", &mp, e))?;
    layout::switch(root, &id, now)?;
    let healthy = match restart(root, rs) {
        Ok(()) => health.map_or(Ok(true), |h| hook(root, h))?,
        Err(_) => false,
    };
    let data = json!({"release": id, "sha256": sha, "previous": before, "healthy": healthy});
    if healthy {
        return Ok(data);
    }
    let Some(prev) = before else {
        return Err(Fail::new(
            Exit::Guard,
            format!("{id} is unhealthy and there is no earlier release to go back to"),
        )
        .instruct("fix the build, then ship again")
        .with_data(data));
    };
    layout::switch(root, &prev, layout::now_ms())?;
    layout::mark_failed(root, &id, layout::now_ms())?;
    let _ = restart(root, rs);
    let mut d = data;
    d["rolled_back_to"] = json!(prev);
    Err(Fail::new(
        Exit::Guard,
        format!("{id} failed health; went back to {prev}"),
    )
    .instruct("the failed release stays in releases/ for a look")
    .with_data(d))
}

pub fn back(root: &Path, rs: Option<&str>) -> Result<Value, Fail> {
    let cur = layout::current(root).ok_or_else(|| Fail::new(Exit::Guard, "no live release"))?;
    let prev = layout::previous(root).ok_or_else(|| {
        Fail::new(
            Exit::Guard,
            format!("no release before {cur} in deploy.log"),
        )
    })?;
    if layout::binary(root, &prev).is_none() {
        return Err(Fail::new(
            Exit::Guard,
            format!("release {prev} has no readable manifest"),
        ));
    }
    layout::switch(root, &prev, layout::now_ms())?;
    restart(root, rs)?;
    Ok(json!({"from": cur, "release": prev}))
}
