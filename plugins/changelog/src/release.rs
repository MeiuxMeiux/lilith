//! Group parsed commits into releases. The log is newest first: commits above the
//! newest version tag are `unreleased`; a tagged commit opens its release and every
//! older commit belongs to it until the next tagged one.

use crate::conv::{draft, Draft};
use crate::parse::Commit;

/// The bucket for commits newer than every tag.
pub const UNRELEASED: &str = "unreleased";

/// One release with its drafts (log order, newest first).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// Sorts releases newest first when compared descending.
    pub sort_key: String,
    /// `YYYY-MM-DD` (UTC) of the tagged commit; empty for unreleased.
    pub date: String,
    pub drafts: Vec<Draft>,
}

/// Sort key for a version tag (`v1.2.3`, `1.2.3`, `v1.2.3-rc.1`), or `None`.
pub fn version_key(tag: &str) -> Option<String> {
    let v = tag.strip_prefix('v').unwrap_or(tag);
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) if !p.is_empty() && p.len() <= 32 => (c, Some(p)),
        Some(_) => return None,
        None => (v, None),
    };
    let nums: Vec<u32> = core
        .split('.')
        .map(|n| n.parse().ok().filter(|_| n.len() <= 6))
        .collect::<Option<_>>()?;
    let [a, b, c] = nums[..] else { return None };
    let tail = pre.map_or("~".to_string(), |p| format!("-{p}"));
    Some(format!("{a:06}.{b:06}.{c:06}{tail}"))
}

/// `YYYY-MM-DD` for unix seconds (UTC, proleptic Gregorian).
pub fn ymd(secs: i64) -> String {
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Releases in log order (unreleased first when present). Releases with no kept
/// drafts still appear so their tag and date are recorded.
pub fn group(commits: &[Commit]) -> Vec<Release> {
    let mut out: Vec<Release> = Vec::new();
    for c in commits {
        let tagged = c
            .tags
            .iter()
            .filter_map(|t| version_key(t).map(|k| (k, t)))
            .max();
        if let Some((key, tag)) = tagged {
            out.push(Release {
                version: tag.clone(),
                sort_key: key,
                date: ymd(c.date),
                drafts: Vec::new(),
            });
        } else if out.is_empty() {
            out.push(Release {
                version: UNRELEASED.into(),
                sort_key: "~".into(),
                date: String::new(),
                drafts: Vec::new(),
            });
        }
        if let (Some(r), Some(d)) = (out.last_mut(), draft(c)) {
            if !r.drafts.iter().any(|x| x.id == d.id) {
                r.drafts.push(d);
            }
        }
    }
    out
}
