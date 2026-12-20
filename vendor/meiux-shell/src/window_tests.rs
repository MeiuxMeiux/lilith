// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

use super::*;
use std::ffi::OsStr;

#[test]
fn offscreen_honored_in_debug_or_with_a_profile_dir() {
    let on = Some(OsStr::new("1"));
    assert_eq!(crate::TEST_ID.offscreen_env, "MEIUX_TEST_OFFSCREEN");
    assert!(offscreen(on, true, false), "debug / agent-debug build");
    assert!(offscreen(on, false, true), "staged release lane exe with --profile-dir");
    assert!(offscreen(on, true, true));
}

#[test]
fn offscreen_ignored_by_a_plain_release_or_without_the_variable() {
    assert!(!offscreen(Some(OsStr::new("1")), false, false), "release on its default profile");
    for v in [None, Some(""), Some("0"), Some("true"), Some("1 ")] {
        assert!(!offscreen(v.map(OsStr::new), true, true), "{v:?}");
    }
}

#[test]
fn offscreen_position_is_far_off_every_monitor() {
    assert_eq!(OFFSCREEN_AT, (-10000.0, -10000.0));
}

#[test]
fn offscreen_window_is_never_shown_on_page_load() {
    assert!(show_on_load(false), "normal launch shows on the first finished load");
    assert!(
        !show_on_load(true),
        "off-screen launch never calls show() (it activates: focus steal)"
    );
}

#[test]
fn offscreen_exstyle_never_activates_and_has_no_taskbar_button() {
    use crate::window_noactivate::*;
    let s = exstyle(WS_EX_APPWINDOW | 0x100);
    assert_eq!(s & WS_EX_NOACTIVATE, WS_EX_NOACTIVATE, "never foreground");
    assert_eq!(s & WS_EX_TOOLWINDOW, WS_EX_TOOLWINDOW, "no taskbar button, no Alt-Tab");
    assert_eq!(s & WS_EX_APPWINDOW, 0, "APPWINDOW would force a taskbar button back");
    assert_eq!(s & 0x100, 0x100, "other bits kept");
}
