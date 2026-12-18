//! Fake probe for doctor tests: canned answers (a pass/warn/fail mix, or all pass) and
//! a log of every call so tests can audit what doctor asked for.

use super::probe::Probe;
use std::cell::RefCell;
use std::path::Path;

#[derive(Default)]
pub struct Fake {
    pub calls: RefCell<Vec<String>>,
    pub all_pass: bool,
}

impl Probe for Fake {
    fn toolchain_file(&self) -> Option<String> {
        self.calls.borrow_mut().push("toolchain_file".into());
        Some("[toolchain]\nchannel = \"1.91.1\"\n".into())
    }
    fn run(&self, prog: &str, args: &[&str]) -> Option<String> {
        self.calls
            .borrow_mut()
            .push(format!("run {prog} {}", args.join(" ")));
        let bad = !self.all_pass;
        match (prog, args.last().copied()) {
            ("rustc", _) if bad => Some("rustc 1.90.0 (old 2025-09-01)".into()),
            ("rustc", _) => Some("rustc 1.91.1 (pinned 2025-11-10)".into()),
            ("just", _) | ("pkg-config", Some("libsoup-3.0")) if bad => None,
            ("pkg-config", Some(lib)) => Some(format!("{lib}-fake")),
            (p, _) => Some(format!("{p} 1.0.0")),
        }
    }
    fn run_all(&self, prog: &str, args: &[&str]) -> Option<String> {
        self.calls
            .borrow_mut()
            .push(format!("run_all {prog} {}", args.join(" ")));
        match prog {
            "rustc" => Some("rustc 1.91.1\nhost: x86_64-unknown-linux-gnu\n".into()),
            _ if self.all_pass => Some("x86_64-unknown-linux-gnu\nwasm32-unknown-unknown\n".into()),
            _ => Some("x86_64-unknown-linux-gnu\n".into()),
        }
    }
    fn free_bytes(&self, path: &Path) -> Option<u64> {
        self.calls
            .borrow_mut()
            .push(format!("free {}", path.display()));
        let data = path.ends_with("data") && !self.all_pass;
        Some(match (path == Path::new("/mnt/c"), self.all_pass) {
            (true, true) => 100 << 30,
            (true, false) => 40 << 30,
            _ if data => 5 << 30,
            _ => 50 << 30,
        })
    }
    fn mode(&self, path: &Path) -> Option<u32> {
        self.calls
            .borrow_mut()
            .push(format!("mode {}", path.display()));
        let dir = path.ends_with("data");
        Some(match (dir, self.all_pass) {
            (true, false) => 0o755,
            (true, true) => 0o700,
            _ => 0o600,
        })
    }
    fn os(&self) -> &str {
        "linux"
    }
}
