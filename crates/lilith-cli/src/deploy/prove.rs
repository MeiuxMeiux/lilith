//! `deploy prove`: the process really runs the live release (lesson: a service ran a
//! different binary path, so deploys shipped nothing). Hashes /proc/<pid>/exe.

use super::layout;
use super::ship::hook;
use crate::contract::{Exit, Fail};
use serde_json::{json, Value};
use std::path::Path;

pub fn pid_from(pid: Option<u32>, pidfile: Option<&Path>) -> Result<u32, Fail> {
    if let Some(p) = pid {
        return Ok(p);
    }
    let f = pidfile.ok_or_else(|| Fail::new(Exit::Usage, "--pid or --pidfile is required"))?;
    let s = std::fs::read_to_string(f)
        .map_err(|e| Fail::new(Exit::Guard, format!("{}: {e}", f.display())))?;
    s.trim()
        .parse()
        .map_err(|_| Fail::new(Exit::Guard, format!("{} holds no pid", f.display())))
}

pub fn prove(root: &Path, pid: u32, health: Option<&str>) -> Result<Value, Fail> {
    let id = layout::current(root).ok_or_else(|| Fail::new(Exit::Guard, "no live release"))?;
    let (_, want) = layout::binary(root, &id).ok_or_else(|| {
        Fail::new(
            Exit::Guard,
            format!("release {id} has no readable manifest"),
        )
    })?;
    let exe = Path::new("/proc").join(pid.to_string()).join("exe");
    let got = layout::sha256(&exe)
        .map_err(|e| Fail::new(Exit::Guard, format!("cannot read pid {pid}'s binary: {e}")))?;
    let healthy = health.map_or(Ok(true), |h| hook(root, h))?;
    let data = json!({"release": id, "pid": pid, "want": want, "running": got, "healthy": healthy});
    if got != want {
        return Err(Fail::new(Exit::Guard, format!("pid {pid} runs a binary that is not live release {id}"))
            .instruct("the service points at another path, or was not restarted; check ExecStart, then restart")
            .with_data(data));
    }
    if !healthy {
        return Err(
            Fail::new(Exit::Guard, "running binary is live but health failed").with_data(data),
        );
    }
    Ok(data)
}
