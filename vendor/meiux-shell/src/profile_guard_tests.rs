// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The non-release profile guard, for any app: a build that is not an official
//! release never opens `<appData>/<release_profile>` without the explicit
//! opt-in. Every path here is under a temp "appData"; the real one is never
//! read. The app keeps its own copy pinning its real names.

use super::super::*;
use super::ID;
use std::collections::BTreeMap;
use std::fs;

const DEV: Build = Build { release: false, opt_in: false };
const OPT_IN: Build = Build { release: false, opt_in: true };
const RELEASE: Build = Build { release: true, opt_in: false };

/// Every file and dir under `root` with its bytes: the "tree hash".
fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let rel = path.strip_prefix(root).unwrap().to_path_buf();
            if path.is_dir() {
                stack.push(path);
                out.insert(rel, Vec::new());
            } else {
                out.insert(rel, fs::read(&path).unwrap());
            }
        }
    }
    out
}

/// A temp "appData" for one test, removed on drop.
struct Tmp(PathBuf);
impl Tmp {
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A temp appData holding a populated release-profile fixture.
fn app_data(tag: &str) -> (Tmp, PathBuf) {
    let tmp =
        Tmp(std::env::temp_dir().join(format!("meiux-profile-guard-{tag}-{}", std::process::id())));
    let _ = fs::remove_dir_all(tmp.path());
    let release = release_profile(&ID, tmp.path());
    fs::create_dir_all(release.join("logs")).unwrap();
    fs::write(release.join("storage-location.json"), format!("{{\"fixture\":\"{tag}\"}}")).unwrap();
    fs::write(release.join("logs/main.log"), "release fixture\n").unwrap();
    (tmp, release)
}

/// What an app's setup does with a resolved profile before Core starts, plus
/// a write standing in for Core: dirs, instance lock, a file.
fn start_on(profile: &Profile) {
    fs::create_dir_all(&profile.user_data).unwrap();
    let guard = crate::instance_lock::acquire(&ID, &profile.user_data).unwrap();
    if let Some(webview) = &profile.webview {
        fs::create_dir_all(webview).unwrap();
    }
    fs::write(profile.user_data.join("diag-level"), "errors").unwrap();
    guard.release();
}

#[test]
fn non_release_without_opt_in_uses_the_dev_dir_and_never_writes_the_release_profile() {
    let (tmp, release) = app_data("dev");
    let before = tree(&release);
    let profile = resolve_for(&ID, None, None, release.clone(), DEV).unwrap();
    start_on(&profile);
    let dev = tmp.path().join(ID.dev_dir);
    assert_eq!(tree(&release), before, "a non-release build wrote under the release profile");
    assert!(!profile.user_data.starts_with(&release), "{}", profile.user_data.display());
    let want = Profile {
        user_data: dev.join(ID.profile_leaf),
        webview: Some(dev.join("webview")),
        source: "dev default",
    };
    assert_eq!(profile, want);
    assert!(dev.join(ID.profile_leaf).join("diag-level").is_file());
}

#[test]
fn the_opt_in_opens_the_release_profile() {
    let (_tmp, release) = app_data("opt-in");
    let profile = resolve_for(&ID, None, None, release.clone(), OPT_IN).unwrap();
    assert_eq!(
        profile,
        Profile { user_data: release.clone(), webview: None, source: ID.opt_in_label }
    );
    start_on(&profile);
    assert!(release.join("diag-level").is_file());
}

#[test]
fn a_release_stamp_keeps_the_release_default() {
    let (_tmp, release) = app_data("release");
    for build in [RELEASE, Build { release: true, opt_in: true }] {
        let profile = resolve_for(&ID, None, None, release.clone(), build).unwrap();
        assert_eq!(
            profile,
            Profile { user_data: release.clone(), webview: None, source: "default" }
        );
    }
}

#[test]
fn the_profile_dir_flag_wins_in_every_build_kind() {
    let dir = if cfg!(windows) { r"C:\stage" } else { "/stage" };
    for build in [DEV, OPT_IN, RELEASE] {
        let got = resolve_for(
            &ID,
            Some(OsStr::new(dir)),
            None,
            PathBuf::from("/c/@meiux/test-app"),
            build,
        )
        .unwrap();
        assert_eq!(
            (got.user_data, got.source),
            (Path::new(dir).join(ID.profile_leaf), PROFILE_ARG)
        );
    }
}

#[test]
fn the_dev_dir_is_a_sibling_of_the_release_profile_never_inside_it() {
    let release = release_profile(&ID, Path::new("/c"));
    assert_eq!(dev_dir(&ID, &release), Ok(Path::new("/c").join(ID.dev_dir)));
    assert!(dev_dir(&ID, Path::new("shell")).is_err(), "no base: refuse, do not nest");
}
