//! Crashguard records: parse `boots.log` (kernel log lines, `boot`/`clean` with `id=`,
//! `ms=`) and decide whether the last N starts form an unclean streak inside the window.

use std::time::Duration;

/// Why this process runs in safe mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Safe {
    /// Unix ms of the oldest unclean start in the streak.
    pub since_ms: u64,
    pub streak: usize,
}

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split(' ')
        .find_map(|t| t.strip_prefix(key)?.strip_prefix('='))
}

/// Parse records: (boot id, ms, ended clean), oldest first.
pub(crate) fn starts(text: &str) -> Vec<(String, u64, bool)> {
    let mut out: Vec<(String, u64, bool)> = Vec::new();
    for l in text.lines() {
        let (Some(id), msg) = (field(l, "id"), l.split(' ').nth(3)) else {
            continue;
        };
        match (msg, field(l, "ms").and_then(|m| m.parse().ok())) {
            (Some("boot"), Some(ms)) => out.push((id.to_string(), ms, false)),
            (Some("clean"), _) => out
                .iter_mut()
                .filter(|s| s.0 == id)
                .for_each(|s| s.2 = true),
            _ => {}
        }
    }
    out
}

/// The verdict over prior starts: the last `n` all unclean and all within `window` of now.
pub fn verdict(text: &str, n: usize, window: Duration, now: u64) -> Option<Safe> {
    let s = starts(text);
    let last = s.get(s.len().checked_sub(n.max(1))?..)?;
    let floor = now.saturating_sub(window.as_millis() as u64);
    let hot = last.iter().all(|(_, ms, clean)| !clean && *ms >= floor);
    hot.then(|| Safe {
        since_ms: last[0].1,
        streak: last.len(),
    })
}
