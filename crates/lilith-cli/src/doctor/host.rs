//! Host disk floor (guardrail W8-04: "disk full" can happen while `df /` shows room).
//! Under WSL the Linux disk is a sparse image on Windows C:, which `df /` cannot see.
//! When `/mnt/c` answers, doctor warns under 60 GB free and fails under 45 GB (the
//! build slot refuses there too). Deletes inside WSL give nothing back to Windows until
//! the owner trims, so every non-pass names `sudo fstrim -v /`.

use super::probe::Probe;
use super::Check;
use std::path::Path;

pub const WARN_GB: u64 = 60;
pub const REFUSE_GB: u64 = 45;
const TRIM: &str = "after big deletes the owner runs `sudo fstrim -v /` (sparse WSL disk)";

pub fn host_c(p: &dyn Probe) -> Option<Check> {
    let id = "disk.host_c";
    if p.os() != "linux" {
        return None;
    }
    let gb = p.free_bytes(Path::new("/mnt/c"))? >> 30;
    let detail = format!("{gb} GB free on Windows C: (warn < {WARN_GB}, refuse < {REFUSE_GB})");
    Some(match gb {
        g if g < REFUSE_GB => Check::fail(
            id,
            detail,
            format!("start no builds; free space on C: (crash dumps, old targets); {TRIM}"),
        ),
        g if g < WARN_GB => Check::warn(
            id,
            detail,
            format!("no new heavy jobs; free space on C:; {TRIM}"),
        ),
        _ => Check::pass(id, detail),
    })
}
