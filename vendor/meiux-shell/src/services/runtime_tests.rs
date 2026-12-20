// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

use std::path::PathBuf;

use super::*;
use crate::services::safe_mode::Skin;

struct Tmp(PathBuf);
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn tmp(tag: &str) -> Tmp {
    Tmp(std::env::temp_dir().join(format!("meiux-runtime-{tag}-{}", std::process::id())))
}

fn hide_alice(s: &str) -> String {
    s.replace("alice", "<user>")
}

fn start(services: Services, t: &Tmp) -> Runtime {
    Runtime::start(&services, &t.0, "Demo", "0.1.0")
}

#[test]
fn every_service_off_writes_nothing_and_refuses_a_bundle() {
    let t = tmp("off");
    SafeMode::enter(&t.0, "flag left from a crash").unwrap();
    let rt = start(Services::OFF, &t);
    rt.log("hello");
    assert!(!rt.log_enabled());
    assert!(!t.0.join("logs").exists(), "no log file when the log is off");
    assert_eq!(rt.support_bundle(), Err(SUPPORT_OFF.to_string()));
    assert!(!rt.safe_mode().active(), "the flag is ignored with safe_mode off");
}

#[test]
fn log_on_writes_the_profile_log() {
    let t = tmp("log");
    let rt = start(Services { log: true, ..Services::OFF }, &t);
    rt.log("started");
    assert_eq!(ShellLog::in_profile(&t.0).tail(5), ["started"]);
}

#[test]
fn support_on_bundles_the_redacted_log_tail_and_facts() {
    let t = tmp("support");
    let rt = start(Services { log: true, support: Some(hide_alice), ..Services::OFF }, &t);
    rt.log(concat!("open /ho", "me/alice/song.wav"));
    let bundle = rt.support_bundle().unwrap();
    assert!(bundle.contains("open /home/<user>/song.wav"), "{bundle}");
    assert!(!bundle.contains("alice"));
    assert!(bundle.contains("\"product\": \"Demo\"") && bundle.contains("\"safeMode\": false"));
}

#[test]
fn support_without_log_bundles_facts_only() {
    let t = tmp("support-nolog");
    let rt = start(Services { support: Some(hide_alice), ..Services::OFF }, &t);
    rt.log("dropped");
    let bundle = rt.support_bundle().unwrap();
    assert!(bundle.contains("\"logTail\": []"), "{bundle}");
}

#[test]
fn safe_mode_on_without_the_flag_is_normal() {
    let t = tmp("safe-none");
    let rt = start(Services { safe_mode: true, ..Services::OFF }, &t);
    assert!(!rt.safe_mode().active() && rt.safe_mode().plugins_allowed());
}

#[test]
fn safe_mode_on_with_the_flag_is_active_logged_and_reported() {
    let t = tmp("safe-set");
    SafeMode::enter(&t.0, "crashed twice").unwrap();
    let services =
        Services { log: true, support: Some(hide_alice), watchdog: false, safe_mode: true };
    let rt = start(services, &t);
    let safe = rt.safe_mode();
    assert!(safe.active() && !safe.plugins_allowed() && !safe.sidecars_allowed());
    assert_eq!(safe.skin(), Skin::Default);
    assert!(ShellLog::in_profile(&t.0).tail(1)[0].starts_with("safe mode"));
    assert!(rt.support_bundle().unwrap().contains("\"safeMode\": true"));
}
