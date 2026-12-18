use std::cmp::Ordering;
use std::fmt;

use crate::Error;

/// `vMAJOR.MINOR.PATCH` with an optional `-pre` suffix that sorts before the release.
/// Pre-release tags order like semver: dot-separated, numeric parts compare as numbers
/// (`rc.9 < rc.10`), numeric before text, a shorter prefix first (`rc < rc.1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    core: [u64; 3],
    /// `true` for a plain release, so it sorts after any pre-release of the same core.
    release: bool,
    pre: String,
}

impl Version {
    pub fn parse(v: &str) -> Result<Self, Error> {
        let rest = v.strip_prefix('v').ok_or(Error::BadVersion)?;
        let (core, pre) = match rest.split_once('-') {
            Some((_, "")) => return Err(Error::BadVersion),
            Some((c, p)) => (c, p),
            None => (rest, ""),
        };
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() != 3 || (!pre.is_empty() && !pre.split('.').all(pre_ident_ok)) {
            return Err(Error::BadVersion);
        }
        let mut out = [0u64; 3];
        for (slot, p) in out.iter_mut().zip(&parts) {
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                return Err(Error::BadVersion);
            }
            *slot = p.parse().map_err(|_| Error::BadVersion)?;
        }
        Ok(Self {
            core: out,
            release: pre.is_empty(),
            pre: pre.to_string(),
        })
    }
}

/// One pre-release part: non-empty ASCII alphanumerics; a numeric part has no leading
/// zero and fits u64, so numeric equality matches string equality (keeps Ord == Eq).
fn pre_ident_ok(id: &str) -> bool {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return false;
    }
    if !id.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    (id == "0" || !id.starts_with('0')) && id.parse::<u64>().is_ok()
}

fn numeric(id: &str) -> Option<u64> {
    if id.bytes().all(|b| b.is_ascii_digit()) {
        id.parse().ok()
    } else {
        None
    }
}

fn cmp_pre(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.split('.'), b.split('.'));
    loop {
        let (p, q) = match (x.next(), y.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(p), Some(q)) => (p, q),
        };
        let o = match (numeric(p), numeric(q)) {
            (Some(m), Some(n)) => m.cmp(&n),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => p.cmp(q),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.core
            .cmp(&other.core)
            .then_with(|| match (self.release, other.release) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => cmp_pre(&self.pre, &other.pre),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c] = self.core;
        write!(f, "v{a}.{b}.{c}")?;
        if !self.release {
            write!(f, "-{}", self.pre)?;
        }
        Ok(())
    }
}
