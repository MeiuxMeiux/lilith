// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

use super::*;
use crate::TEST_ID as ID;

#[path = "profile_guard_tests.rs"]
mod guard;

/// An official release build, no opt-in.
const RELEASE: Build = Build { release: true, opt_in: false };

fn default() -> PathBuf {
    PathBuf::from(concat!("/ho", "me/u/.config/@meiux/test-app"))
}

fn abs(unix: &'static str, win: &'static str) -> &'static str {
    if cfg!(windows) {
        win
    } else {
        unix
    }
}

fn args(list: &[&str]) -> Vec<OsString> {
    std::iter::once("app").chain(list.iter().copied()).map(OsString::from).collect()
}

#[test]
fn unset_or_empty_keeps_the_release_default_profile_and_webview() {
    let expect = Profile { user_data: default(), webview: None, source: "default" };
    assert_eq!(resolve_for(&ID, None, None, default(), RELEASE), Ok(expect.clone()));
    assert_eq!(resolve_for(&ID, None, Some(OsStr::new("")), default(), RELEASE), Ok(expect));
}

#[test]
fn an_absolute_override_moves_profile_and_webview_inside_it() {
    let dir = abs("/stage/profile", r"C:\stage\profile");
    let d = Some(OsStr::new(dir));
    for got in [
        resolve_for(&ID, d, None, default(), RELEASE),
        resolve_for(&ID, None, d, default(), RELEASE),
    ] {
        let got = got.unwrap();
        assert_eq!(got.user_data, Path::new(dir).join(ID.profile_leaf));
        assert_eq!(got.webview, Some(Path::new(dir).join("webview")));
    }
}

#[test]
fn the_arg_beats_the_env_which_beats_the_default() {
    let (a, e) = (abs("/arg", r"C:\arg"), abs("/env", r"C:\env"));
    let got =
        resolve_for(&ID, Some(OsStr::new(a)), Some(OsStr::new(e)), default(), RELEASE).unwrap();
    assert_eq!((got.user_data, got.source), (Path::new(a).join(ID.profile_leaf), PROFILE_ARG));
    let got = resolve_for(&ID, None, Some(OsStr::new(e)), default(), RELEASE).unwrap();
    assert_eq!((got.user_data, got.source), (Path::new(e).join(ID.profile_leaf), ID.profile_env));
}

#[test]
fn a_relative_override_is_refused_naming_its_source() {
    let err =
        resolve_for(&ID, None, Some(OsStr::new("stage/profile")), default(), RELEASE).unwrap_err();
    assert!(err.contains(ID.profile_env), "{err}");
    let err =
        resolve_for(&ID, Some(OsStr::new("stage/profile")), None, default(), RELEASE).unwrap_err();
    assert!(err.contains(PROFILE_ARG), "{err}");
}

#[test]
fn the_flag_parses_in_both_spellings_and_the_last_wins() {
    assert_eq!(arg_value(args(&[])), Ok(None));
    assert_eq!(arg_value(args(&["--other", "x"])), Ok(None));
    assert_eq!(arg_value(args(&["--profile-dir", "/p"])), Ok(Some("/p".into())));
    assert_eq!(arg_value(args(&["--profile-dir=/p"])), Ok(Some("/p".into())));
    assert_eq!(
        arg_value(args(&["--profile-dir=/a", "--profile-dir", "/b"])),
        Ok(Some("/b".into()))
    );
    // The program name itself is never read as the flag.
    assert_eq!(arg_value(vec![OsString::from("--profile-dir=/x")]), Ok(None));
    // Similar-looking flags are not ours.
    assert_eq!(arg_value(args(&["--profile-directory=/p"])), Ok(None));
}

#[test]
fn the_flag_without_a_value_is_an_error() {
    assert!(arg_value(args(&["--profile-dir"])).unwrap_err().contains(PROFILE_ARG));
    assert!(arg_value(args(&["--profile-dir="])).is_err());
}

#[cfg(not(feature = "test-profile"))]
#[test]
fn without_the_feature_the_variable_is_never_read() {
    assert_eq!(override_value(&ID), None);
}

#[test]
fn the_startup_line_keeps_the_old_prefix_and_carries_the_guard_marker() {
    let p = Profile { user_data: PathBuf::from("/s/p/App"), webview: None, source: PROFILE_ARG };
    let line = startup_line(ID.log_tag, &p);
    assert!(line.starts_with("meiux-test: profile "), "{line}");
    assert!(line.ends_with(&format!("(from --profile-dir) [{GUARD_MARKER}]")), "{line}");
    assert_eq!(GUARD_MARKER, "profile-dir-guard/1");
}
