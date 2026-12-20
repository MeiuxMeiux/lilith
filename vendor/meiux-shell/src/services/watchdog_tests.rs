// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

use super::*;
use std::cell::Cell;
use std::time::Instant;

struct FakeClock(Cell<Instant>);
impl Clock for FakeClock {
    fn now(&self) -> Instant {
        self.0.get()
    }
}

/// Plays a script of (seconds up, exit) runs, advancing the clock.
struct Script<'a> {
    clock: &'a FakeClock,
    runs: Vec<(u64, Exit)>,
    launched: usize,
}
impl Launcher for Script<'_> {
    fn run(&mut self) -> Exit {
        let (secs, exit) = self.runs[self.launched];
        self.launched += 1;
        self.clock.0.set(self.clock.0.get() + Duration::from_secs(secs));
        exit
    }
}

fn supervise(tag: &str, runs: Vec<(u64, Exit)>) -> (Outcome, usize, bool) {
    let profile = std::env::temp_dir().join(format!("meiux-watchdog-{tag}-{}", std::process::id()));
    let clock = FakeClock(Cell::new(Instant::now()));
    let mut script = Script { clock: &clock, runs, launched: 0 };
    let outcome = Watchdog::new(Some(profile.clone())).supervise(&mut script, &clock);
    let flagged = SafeMode::read(&profile, true).active();
    let _ = std::fs::remove_dir_all(&profile);
    (outcome, script.launched, flagged)
}

#[test]
fn a_clean_quit_launches_once_and_sets_nothing() {
    assert_eq!(supervise("clean", vec![(10, Exit::Clean)]), (Outcome::Clean, 1, false));
}

#[test]
fn one_crash_relaunches_once() {
    let runs = vec![(1, Exit::Crash), (60, Exit::Clean)];
    assert_eq!(supervise("once", runs), (Outcome::Clean, 2, false));
}

#[test]
fn a_second_crash_sets_safe_mode_and_stops() {
    let runs = vec![(1, Exit::Crash), (2, Exit::Crash), (9, Exit::Clean)];
    assert_eq!(supervise("twice", runs), (Outcome::SafeMode, 2, true));
}

#[test]
fn the_launchers_profile_wins_and_none_fails_closed() {
    struct Crashy(Option<PathBuf>);
    impl Launcher for Crashy {
        fn run(&mut self) -> Exit {
            Exit::Crash
        }
        fn profile(&self) -> Option<PathBuf> {
            self.0.clone()
        }
    }
    let clock = FakeClock(Cell::new(Instant::now()));
    let dir = std::env::temp_dir().join(format!("meiux-watchdog-learned-{}", std::process::id()));
    assert_eq!(
        Watchdog::new(None).supervise(&mut Crashy(Some(dir.clone())), &clock),
        Outcome::SafeMode
    );
    assert!(SafeMode::read(&dir, true).active());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(Watchdog::new(None).supervise(&mut Crashy(None), &clock), Outcome::FlagFailed);
}

#[test]
fn a_stable_run_between_crashes_resets_the_count() {
    let runs = vec![(1, Exit::Crash), (301, Exit::Crash), (2, Exit::Crash)];
    assert_eq!(supervise("stable", runs), (Outcome::SafeMode, 3, true));
}
