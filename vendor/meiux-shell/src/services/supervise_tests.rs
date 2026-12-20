// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

use super::*;
use crate::services::SafeMode;

fn scratch(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("meiux-supervise-{tag}-{}", std::process::id()))
}

#[test]
fn clean_and_refusal_codes_are_not_crashes() {
    assert_eq!(exit_of(Some(0)), Exit::Clean);
    assert_eq!(exit_of(Some(startup_refusal::EXIT_CODE)), Exit::Clean);
    assert_eq!(exit_of(Some(101)), Exit::Crash, "a Rust panic");
    assert_eq!(exit_of(Some(1)), Exit::Crash);
    assert_eq!(exit_of(None), Exit::Crash, "killed by a signal");
}

#[test]
fn the_supervisor_passes_a_clean_code_on_and_fails_after_two_crashes() {
    assert_eq!(code_for(Outcome::Clean, 2), 2);
    assert_eq!(code_for(Outcome::SafeMode, 0), CRASHED);
    assert_eq!(code_for(Outcome::FlagFailed, 0), CRASHED);
}

#[test]
fn watchdog_off_or_child_never_supervises() {
    assert_eq!(supervise_if_enabled(&Services::OFF, "meiux-test"), None);
}

#[test]
fn the_report_round_trips_the_profile() {
    let dir = scratch("report");
    std::fs::create_dir_all(&dir).unwrap();
    let report = dir.join("r.txt");
    let launcher =
        ProcessLauncher { exe: "x".into(), args: vec![], report: report.clone(), last_code: 0 };
    assert_eq!(launcher.profile(), None, "no report yet");
    write_report(&report, Path::new("/p/Demo"));
    assert_eq!(launcher.profile(), Some(PathBuf::from("/p/Demo")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A real child (`sh`) that reports a profile and crashes: launched twice,
/// then the profile it reported carries the safe-mode flag.
#[cfg(unix)]
#[test]
fn a_real_child_crashing_twice_flags_its_reported_profile() {
    let dir = scratch("child");
    std::fs::create_dir_all(&dir).unwrap();
    let profile = dir.join("profile");
    let count = dir.join("count");
    let script = format!(
        "echo x >> '{}'; printf '%s' '{}' > \"${CHILD_ENV}\"; exit 3",
        count.display(),
        profile.display()
    );
    let args = vec!["-c".into(), script.into()];
    let mut launcher =
        ProcessLauncher { exe: "sh".into(), args, report: dir.join("r.txt"), last_code: 0 };
    let outcome = Watchdog::new(None).supervise(&mut launcher, &SystemClock);
    assert_eq!(outcome, Outcome::SafeMode);
    assert_eq!(launcher.last_code, 3);
    assert_eq!(
        std::fs::read_to_string(&count).unwrap().lines().count(),
        2,
        "relaunched exactly once"
    );
    assert!(SafeMode::read(&profile, true).active());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_spawn_failure_counts_as_a_crash() {
    let mut launcher = ProcessLauncher {
        exe: "/nonexistent/meiux-app".into(),
        args: vec![],
        report: scratch("none"),
        last_code: 0,
    };
    assert_eq!(launcher.run(), Exit::Crash);
    assert_eq!(launcher.last_code, CRASHED);
}
