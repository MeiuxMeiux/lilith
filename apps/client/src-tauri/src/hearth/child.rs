//! Spawning and ending one lilithd child (no console window on Windows; SIGTERM
//! first on Unix so lilithd shuts down cleanly and its crashguard sees no crash).

use std::fs::{self, OpenOptions};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::Launch;

/// SIGTERM to the end of the wait: lilithd's graceful shutdown gets this long.
const GRACE: Duration = Duration::from_secs(5);
pub(super) const TICK: Duration = Duration::from_millis(50);
/// The only variables lilithd inherits: it refuses to boot with a secret-looking one, and
/// whatever the tray was started with is none of its business.
pub(super) const KEEP_ENV: [&str; 10] = [
    "PATH",
    "HOME",
    "USERPROFILE",
    "LOCALAPPDATA",
    "APPDATA",
    "SystemRoot",
    "TEMP",
    "TMP",
    "TMPDIR",
    "LANG",
];

pub(super) fn spawn(l: &Launch) -> std::io::Result<Child> {
    if let Some(dir) = l.log.parent() {
        fs::create_dir_all(dir)?;
    }
    let log = OpenOptions::new().create(true).append(true).open(&l.log)?;
    let mut cmd = Command::new(&l.exe);
    cmd.args(&l.args)
        .current_dir(&l.cwd)
        .env_clear()
        .envs(
            KEEP_ENV
                .iter()
                .filter_map(|k| std::env::var_os(k).map(|v| (k, v))),
        )
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::from(log));
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: prctl only, async-signal-safe: lilithd gets SIGTERM if the tray dies.
        unsafe {
            cmd.pre_exec(
                || match libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) {
                    0 => Ok(()),
                    _ => Err(std::io::Error::last_os_error()),
                },
            );
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashes up
    }
    cmd.spawn()
}

pub(super) fn terminate(child: &mut Child) -> String {
    #[cfg(unix)]
    {
        let pid = libc::pid_t::try_from(child.id()).unwrap_or(0);
        // SAFETY: kill(2) with our own child's pid and a plain signal number.
        if pid > 0 && unsafe { libc::kill(pid, libc::SIGTERM) } == 0 {
            let end = Instant::now() + GRACE;
            while Instant::now() < end {
                if let Ok(Some(status)) = child.try_wait() {
                    return format!("stopped: {status}");
                }
                std::thread::sleep(TICK);
            }
        }
    }
    let _ = child.kill();
    match child.wait() {
        Ok(status) => format!("stopped: {status}"),
        Err(e) => format!("stop failed: {e}"),
    }
}
