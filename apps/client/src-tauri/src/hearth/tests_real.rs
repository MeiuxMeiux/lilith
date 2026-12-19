//! The card's Linux smoke on the real binary (skips when it is not built).

use std::path::{Path, PathBuf};

use super::super::tray::healthy;
use super::super::{launch, port_file, Phase, Supervisor};
#[cfg(unix)]
use super::tests_run::{alive, fast, kill9, until};

/// (lilithd, repo root) when the debug binary and the admin UI dist are both built.
fn real_lilithd() -> Option<(PathBuf, PathBuf)> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let exe = repo.join("target/debug/lilithd");
    (exe.exists() && repo.join("ui/admin/shell/dist").is_dir()).then_some((exe, repo))
}

/// The card's Linux smoke on the real binary: start, kill -9, restart, Quit.
#[cfg(unix)]
#[test]
fn real_lilithd_restarts_after_kill_9_and_quits_clean() {
    let Some((exe, repo)) = real_lilithd() else {
        eprintln!("SKIP: no target/debug/lilithd or ui/admin/shell/dist");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let toml = dir.path().join("lilith.toml");
    std::fs::write(
        &toml,
        "name = \"Nocturne\"\nslug = \"nocturne\"\ndata_dir = \"data\"\n",
    )
    .unwrap();
    let port = port_file(&dir.path().join("hearth.port")).unwrap();
    // The tray's own command line, with the repo standing in for the install dir.
    let sup = Supervisor::start(launch(&exe, &repo, &toml, port), fast()).unwrap();
    let first = until(&sup, 60, |s| s.token.is_some());
    let green = |what| {
        (0..300).any(|_| {
            healthy(port) || {
                std::thread::sleep(std::time::Duration::from_millis(100));
                false
            }
        }) || panic!("{what}: never healthy")
    };
    green("first boot");
    assert!(dir.path().join("logs/lilithd.log").exists());
    kill9(first.pid.unwrap());
    let second = until(&sup, 60, |s| s.starts == 2 && s.token.is_some());
    assert_ne!(first.token, second.token);
    green("after kill -9");
    sup.stop();
    assert!(!alive(second.pid.unwrap()), "Quit left lilithd running");
    assert!(!healthy(port), "the port still answers after Quit");
    assert_eq!(sup.status().phase, Phase::Stopped);
}
