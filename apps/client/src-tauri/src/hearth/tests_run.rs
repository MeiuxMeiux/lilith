//! The supervisor on a scratch child: a shell script in a TempDir that prints a fresh
//! token per boot and records the environment it was given.

use std::path::Path;
use std::time::{Duration, Instant};

use super::super::{Backoff, Launch, Phase, Status, Supervisor};

pub(super) fn fast() -> Backoff {
    Backoff {
        base: Duration::from_millis(50),
        cap: Duration::from_millis(200),
        stable: Duration::from_secs(60),
    }
}

pub(super) fn until(s: &Supervisor, secs: u64, ok: impl Fn(&Status) -> bool) -> Status {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        let st = s.status();
        if ok(&st) {
            return st;
        }
        assert!(Instant::now() < end, "timed out: {st:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(unix)]
pub(super) fn alive(pid: u32) -> bool {
    // SAFETY: signal 0 only checks that the pid exists.
    unsafe { libc::kill(libc::pid_t::try_from(pid).unwrap_or(0), 0) == 0 }
}

#[cfg(unix)]
pub(super) fn kill9(pid: u32) {
    // SAFETY: SIGKILL to the test's own grandchild pid.
    assert_eq!(
        unsafe { libc::kill(libc::pid_t::try_from(pid).unwrap_or(0), libc::SIGKILL) },
        0
    );
}

/// A child that prints a fresh token per boot, then sleeps until signalled.
#[cfg(unix)]
fn script(dir: &Path) -> Launch {
    let body = "#!/bin/sh\nenv > env.txt\necho 'lilithd: no owner yet.'\n\
                echo '  http://localhost:1/admin/setup#tok'\n\
                printf 'lilithd: hearth-token %064x\\n' $$\nexec sleep 600\n";
    let exe = dir.join("fake-lilithd");
    std::fs::write(&exe, body).unwrap();
    std::fs::set_permissions(&exe, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    Launch {
        exe,
        args: vec![],
        cwd: dir.into(),
        log: dir.join("logs/lilithd.log"),
    }
}

#[cfg(unix)]
#[test]
fn kill_9_restarts_with_a_new_token_and_stop_leaves_no_process() {
    let dir = tempfile::tempdir().unwrap();
    let sup = Supervisor::start(script(dir.path()), fast()).unwrap();
    let first = until(&sup, 10, |s| s.token.is_some() && s.setup.is_some());
    assert_eq!((first.phase, first.starts), (Phase::Up, 1));
    let pid1 = first.pid.unwrap();
    kill9(pid1);
    let second = until(&sup, 10, |s| s.starts == 2 && s.token.is_some());
    let pid2 = second.pid.unwrap();
    assert_ne!(pid1, pid2);
    assert_ne!(
        first.token, second.token,
        "a restart brings a new boot token"
    );
    assert!(
        second.last_exit.as_deref().unwrap_or("").contains("signal"),
        "{second:?}"
    );
    sup.stop();
    let end = sup.status();
    assert_eq!(
        (end.phase, end.pid, end.token),
        (Phase::Stopped, None, None)
    );
    assert!(!alive(pid2), "Quit left lilithd running");
    assert!(dir.path().join("logs/lilithd.log").exists());
    let env = std::fs::read_to_string(dir.path().join("env.txt")).unwrap();
    assert!(
        env.contains("PATH=") && !env.contains("CARGO"),
        "the tray's env leaked: {env}"
    );
}

#[test]
fn a_missing_binary_keeps_retrying_and_stops_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let l = Launch {
        exe: dir.path().join("nope"),
        args: vec![],
        cwd: dir.path().into(),
        log: dir.path().join("l.log"),
    };
    let sup = Supervisor::start(l, fast()).unwrap();
    until(&sup, 5, |s| {
        s.last_exit
            .as_deref()
            .is_some_and(|e| e.starts_with("could not start"))
    });
    sup.stop();
    assert_eq!(sup.status().phase, Phase::Stopped);
}
