// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! U2a rows (MEIUX-URI 5): own host handled, foreign host forwarded with one
//! argument to the registry exe (scratch root, fake exe), missing sibling ->
//! notice, flood -> 1/s, T6 argv selection.

use super::*;
use std::{collections::HashMap, fs};

/// A scratch root under the OS temp dir, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("meiux-link-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        Self(dir)
    }

    fn fake_exe(&self, name: &str) -> PathBuf {
        let exe = self.0.join(name);
        fs::write(&exe, "#!/bin/sh\nprintf '%s\\n' \"$#\" \"$@\" > \"$0.args\"\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        }
        exe
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Parser stand-in: `meiux://<app>/...` with a-z app; anything else refused.
#[derive(Default)]
struct Fake {
    installed: HashMap<String, PathBuf>,
    spawned: Vec<(PathBuf, String)>,
    fail_spawn: bool,
}

impl LinkEnv for Fake {
    fn parse(&self, raw: &str) -> Result<Target, &'static str> {
        let rest = raw.strip_prefix("meiux://").ok_or("scheme")?;
        let app = rest.split('/').next().unwrap_or_default();
        if app.is_empty() || !app.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err("unknown_app");
        }
        Ok(Target { app: app.into(), canonical: raw.into() })
    }
    fn launch_path(&self, app: &str) -> Option<PathBuf> {
        self.installed.get(app).cloned()
    }
    fn spawn(&mut self, exe: &Path, link: &str) -> io::Result<()> {
        if self.fail_spawn {
            return Err(io::Error::other("no"));
        }
        self.spawned.push((exe.into(), link.into()));
        Ok(())
    }
}

fn argv(items: &[&str]) -> Vec<String> {
    std::iter::once("/bin/nocturne").chain(items.iter().copied()).map(String::from).collect()
}

fn run(env: &mut Fake, items: &[&str]) -> Delivery {
    deliver(&argv(items), "nocturne", env, &mut RateGate::default(), Instant::now())
}

#[test]
fn own_host_is_handled_locally_and_spawns_nothing() {
    let mut env = Fake::default();
    let got = run(&mut env, &["meiux://nocturne/open"]);
    let want = Target { app: "nocturne".into(), canonical: "meiux://nocturne/open".into() };
    assert_eq!(got, Delivery::Local(want));
    assert!(env.spawned.is_empty());
}

#[test]
fn foreign_host_spawns_the_registry_exe_with_one_argument() {
    let root = Scratch::new("forward");
    let exe = root.fake_exe("vesper");
    let mut env = Fake::default();
    env.installed.insert("vesper".into(), exe.clone());
    let link = "meiux://vesper/open";
    assert_eq!(run(&mut env, &[link]), Delivery::Forwarded { app: "vesper".into() });
    assert_eq!(env.spawned, vec![(exe, link.to_string())]);
}

#[test]
fn missing_sibling_gives_the_notice() {
    let root = Scratch::new("missing");
    let mut env = Fake::default();
    // Listed but its exe is gone: not installed (MEIUX-PLUGIN 2.1).
    env.installed.insert("vesper".into(), root.0.join("gone.exe"));
    let notice = "This link is for Vesper, which is not installed.".to_string();
    let want = Delivery::NotInstalled { app: "vesper".into(), notice: notice.clone() };
    assert_eq!(run(&mut env, &["meiux://vesper/open"]), want);
    let want = Delivery::NotInstalled { app: "vizeiux".into(), notice: not_installed("vizeiux") };
    assert_eq!(run(&mut env, &["meiux://vizeiux/open"]), want);
    assert!(env.spawned.is_empty());
}

#[test]
fn spawn_failure_is_reported_not_retried() {
    let root = Scratch::new("fail");
    let mut env = Fake { fail_spawn: true, ..Fake::default() };
    env.installed.insert("vesper".into(), root.fake_exe("vesper"));
    let got = run(&mut env, &["meiux://vesper/open"]);
    assert_eq!(got, Delivery::SpawnFailed { app: "vesper".into() });
}

#[test]
fn refused_link_reaches_no_handler() {
    let mut env = Fake::default();
    assert_eq!(run(&mut env, &["meiux://Evil/open"]), Delivery::Refused("unknown_app"));
    assert!(env.spawned.is_empty());
}

#[test]
fn flood_passes_one_link_per_second() {
    let root = Scratch::new("flood");
    let mut env = Fake::default();
    env.installed.insert("vesper".into(), root.fake_exe("vesper"));
    let (mut gate, t0) = (RateGate::default(), Instant::now());
    let args = argv(&["meiux://vesper/open"]);
    let outcomes: Vec<Delivery> = (0..20u64)
        .map(|i| {
            deliver(&args, "nocturne", &mut env, &mut gate, t0 + Duration::from_millis(i * 100))
        })
        .collect();
    let passed = outcomes.iter().filter(|d| **d != Delivery::Dropped).count();
    // t = 0 ms and t = 1000 ms pass; 1100..1900 ms are inside the second window.
    assert_eq!(passed, 2, "{outcomes:?}");
    assert_eq!(env.spawned.len(), 2);
    let later = deliver(&args, "nocturne", &mut env, &mut gate, t0 + Duration::from_millis(2_000));
    assert_eq!(later, Delivery::Forwarded { app: "vesper".into() });
}

#[test]
fn t6_only_the_link_element_counts() {
    let mut env = Fake::default();
    let got = run(&mut env, &["--inspect=9229", "meiux://nocturne/open", "--no-sandbox"]);
    assert!(matches!(got, Delivery::Local(_)), "{got:?}");
    assert_eq!(
        link_arg(&argv(&["--flag", "MEIUX://nocturne/open"])),
        Some("MEIUX://nocturne/open")
    );
    // No link, or two links: act on nothing.
    assert_eq!(run(&mut env, &["--flag"]), Delivery::NoLink);
    assert_eq!(run(&mut env, &["meiux://nocturne/open", "meiux://vesper/open"]), Delivery::NoLink);
    // argv[0] is the exe, never the link.
    assert_eq!(link_arg(&["meiux://nocturne/open".to_string()]), None);
}

#[test]
fn forward_command_carries_exactly_the_link() {
    let link = "meiux://vesper/open?path=%2Fa%20b.wav";
    let cmd = forward_command(Path::new("/opt/vesper/vesper"), link);
    let args: Vec<_> = cmd.get_args().collect();
    assert_eq!(args, vec![std::ffi::OsStr::new(link)]);
}

#[cfg(unix)]
#[test]
fn real_spawn_hands_the_fake_exe_one_argument() {
    let root = Scratch::new("exec");
    let exe = root.fake_exe("vesper");
    let link = "meiux://vesper/open?path=%2Fa%20b.wav";
    let status = forward_command(&exe, link).status().expect("fake exe runs");
    assert!(status.success());
    let seen = fs::read_to_string(root.0.join("vesper.args")).unwrap();
    assert_eq!(seen, format!("1\n{link}\n"));
}
