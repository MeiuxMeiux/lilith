//! Settings (W7-02), read live by the host from `settings.schema.json` values: the
//! archive base URL and paths (empty base = the archive source is off), worker pacing,
//! shrinkage and the labelling budget (micro-dollars, default 0: free labellers only).
//! A missing or malformed key keeps its default.

use serde_json::Value;

use crate::aggregate::Shrink;
use crate::source::ArchiveApi;
use crate::worker::Pace;

/// Everything the settings decide.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// `https://host[:port]` with no path; empty = archive off.
    pub archive_base: String,
    pub api: ArchiveApi,
    pub pace: Pace,
    pub shrink: Shrink,
    pub label_budget_micros: i64,
    /// Worker steps per minute tick.
    pub steps_per_tick: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            archive_base: String::new(),
            api: ArchiveApi::default(),
            pace: Pace::default(),
            shrink: Shrink::default(),
            label_budget_micros: 0,
            steps_per_tick: 5,
        }
    }
}

/// A path setting: starts with `/`, no scheme, no `?`, at most 200 characters.
fn path_ok(p: &str) -> bool {
    p.starts_with('/') && !p.contains("://") && !p.contains('?') && p.len() <= 200
}

/// The base only if it is an `https://` origin (no path, query or credentials).
fn base_ok(b: &str) -> bool {
    let Some(rest) = b.strip_prefix("https://") else {
        return false;
    };
    !rest.is_empty() && rest.len() <= 200 && !rest.contains(['/', '?', '#', '@', ' '])
}

/// Parse saved settings JSON (`None` or bad JSON = defaults).
pub fn parse(json: Option<&str>) -> Settings {
    let mut s = Settings::default();
    let Some(v) = json.and_then(|j| serde_json::from_str::<Value>(j).ok()) else {
        return s;
    };
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::trim);
    let int = |k: &str, lo: i64, hi: i64| {
        v.get(k)
            .and_then(Value::as_i64)
            .filter(|n| (lo..=hi).contains(n))
    };
    if let Some(b) = text("archive_base").filter(|b| base_ok(b)) {
        s.archive_base = b.trim_end_matches('/').to_string();
    }
    if let Some(p) = text("posts_path").filter(|p| path_ok(p)) {
        s.api.posts = p.into();
    }
    if let Some(p) = text("comments_path").filter(|p| path_ok(p)) {
        s.api.comments = p.into();
    }
    let param_ok = |p: &&str| {
        (1..=40).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    if let Some(p) = text("community_param").filter(param_ok) {
        s.api.community_param = p.into();
    }
    s.pace.gap_ms = int("gap_ms", 250, 50_000).unwrap_or(s.pace.gap_ms);
    s.pace.limit = int("page_limit", 1, 500).map_or(s.pace.limit, |n| n as usize);
    s.pace.refresh_ms = int("refresh_ms", 60_000, 30 * 86_400_000).unwrap_or(s.pace.refresh_ms);
    s.pace.backoff_ms = int("backoff_ms", 1_000, 86_400_000).unwrap_or(s.pace.backoff_ms);
    s.shrink.prior_k = int("prior_k", 0, 10_000).map_or(s.shrink.prior_k, |n| n as f64);
    s.shrink.min_n = int("min_n", 0, 1_000_000).unwrap_or(s.shrink.min_n);
    s.label_budget_micros = int("label_budget_micros", 0, i64::MAX).unwrap_or(0);
    s.steps_per_tick = int("steps_per_tick", 0, 60).map_or(s.steps_per_tick, |n| n as usize);
    s
}
