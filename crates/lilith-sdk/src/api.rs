//! Plugin API version: `"MAJOR.MINOR"`. Majors break, minors only add.

use std::fmt;

/// The API this SDK implements. Its major equals the kernel's `PLUGIN_API`.
pub const API: ApiVersion = ApiVersion { major: 1, minor: 0 };

/// A parsed `api = "MAJOR.MINOR"` field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ApiVersion {
    pub major: u32,
    pub minor: u32,
}

/// How a manifest's API compares with the host's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compat {
    /// Same major, minor not newer.
    Ok,
    /// Same major, newer minor: loads, but features it relies on may be missing.
    NewerMinor,
    /// Different major: refused.
    Incompatible,
}

impl ApiVersion {
    /// Parse `"MAJOR.MINOR"` (digits only, no leading `+`, no extra parts).
    pub fn parse(s: &str) -> Option<Self> {
        let (a, b) = s.split_once('.')?;
        let num = |p: &str| {
            (!p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
                .then(|| p.parse().ok())
                .flatten()
        };
        Some(Self {
            major: num(a)?,
            minor: num(b)?,
        })
    }

    /// Compare a plugin's declared API (`self`) against the host's `host`.
    pub fn compat(self, host: ApiVersion) -> Compat {
        if self.major != host.major {
            Compat::Incompatible
        } else if self.minor > host.minor {
            Compat::NewerMinor
        } else {
            Compat::Ok
        }
    }
}

impl fmt::Display for ApiVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}
