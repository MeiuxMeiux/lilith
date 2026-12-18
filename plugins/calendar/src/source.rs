//! The ics-in import address: checked before it is stored (https, an allowlisted
//! calendar host, no credentials, no IP literal: the SSRF guard ahead of egress, which
//! checks again at resolve time), then sealed by the host vault. Never stored plain.

use crate::error::{CalError, Result};
use crate::store::Calendar;

/// The egress capability the import fetch is made under.
pub const CAP_IMPORT: &str = "calendar:import";
/// Hosts that serve secret ICS addresses (Google, Outlook, iCloud). Host egress
/// registers exactly these for [`CAP_IMPORT`].
pub const IMPORT_HOSTS: &[&str] = &[
    "calendar.google.com",
    "outlook.office365.com",
    "outlook.live.com",
    "*.icloud.com",
];
/// Longest address accepted.
pub const MAX_URL: usize = 2048;
/// The one import source id.
pub const ICS_IN: &str = "ics-in";

/// Seals the address with the vault (purpose `import`). Fails closed.
pub trait Seal: Send + Sync {
    fn seal(&self, plain: &[u8]) -> std::result::Result<Vec<u8>, String>;
    fn open(&self, sealed: &[u8]) -> std::result::Result<Vec<u8>, String>;
}

/// Why a fetch failed: a category, safe to store and show (never the address).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchFail {
    Blocked,
    Timeout,
    TooLarge,
    Status(u16),
    Network,
}

impl std::fmt::Display for FetchFail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Blocked => f.write_str("blocked by egress"),
            Self::Timeout => f.write_str("timeout"),
            Self::TooLarge => f.write_str("too large"),
            Self::Status(s) => write!(f, "answered {s}"),
            Self::Network => f.write_str("connection failed"),
        }
    }
}

/// GETs an address through `lilith-egress` under [`CAP_IMPORT`].
pub trait Fetch: Send + Sync {
    fn get(&self, url: &str) -> std::result::Result<Vec<u8>, FetchFail>;
}

/// Does `host` match an [`IMPORT_HOSTS`] entry (`*.x` = any subdomain, never the apex)?
pub fn host_allowed(host: &str) -> bool {
    IMPORT_HOSTS.iter().any(|p| match p.strip_prefix("*.") {
        Some(sfx) => host.len() > sfx.len() + 1 && host.ends_with(&format!(".{sfx}")),
        None => host == *p,
    })
}

/// The canonical `https://` address, or why not. `webcal://` reads as https.
pub fn check_url(raw: &str) -> Result<String> {
    let bad = |why: &str| CalError::Invalid(format!("import address: {why}"));
    let s = raw.trim();
    if s.len() > MAX_URL || s.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(bad("too long or has spaces"));
    }
    let lower = s.to_ascii_lowercase();
    let rest = if lower.starts_with("https://") {
        &s[8..]
    } else if lower.starts_with("webcal://") {
        &s[9..]
    } else {
        return Err(bad("must start with https:// or webcal://"));
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    if authority.contains('@') {
        return Err(bad("credentials are not allowed"));
    }
    if authority.contains(':') || authority.starts_with('[') {
        return Err(bad("no ports or IP literals"));
    }
    let host = authority.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return Err(bad("no IP literals"));
    }
    if !host_allowed(&host) {
        return Err(bad("host is not a known calendar service"));
    }
    Ok(format!("https://{host}{tail}"))
}

impl Calendar {
    /// Check, seal and store the import address (replaces the previous one).
    pub fn set_import(&self, raw: &str, seal: &dyn Seal) -> Result<()> {
        let url = check_url(raw)?;
        let sealed = seal.seal(url.as_bytes()).map_err(CalError::Seal)?;
        let sql = "INSERT INTO calendar_sources (id, url_sealed, updated_ms) VALUES (?1, ?2, ?3)
            ON CONFLICT (id) DO UPDATE SET url_sealed = ?2, updated_ms = ?3";
        // A new address syncs on the next tick, not up to 10 minutes later.
        let due = "UPDATE calendar_sync SET last_try_ms = 0 WHERE source = ?1";
        self.store.write(|t| {
            t.execute(sql, (ICS_IN, sealed, self.now()))?;
            t.execute(due, [ICS_IN])
        })?;
        Ok(())
    }

    /// Busy spans in the live generation (0 when nothing is imported).
    pub(crate) fn import_count(&self) -> Result<i64> {
        let sql = "SELECT count FROM calendar_sync WHERE source = ?1";
        let row = self.store.read(|t| t.opt::<(i64,)>(sql, [ICS_IN]))?;
        Ok(row.map_or(0, |r| r.0))
    }

    /// Stop importing (the address is cleared; old busy blocks stop counting).
    pub fn clear_import(&self) -> Result<()> {
        let sql = "UPDATE calendar_sources SET url_sealed = NULL, updated_ms = ?2 WHERE id = ?1";
        self.store.write(|t| t.execute(sql, (ICS_IN, self.now())))?;
        Ok(())
    }

    /// The sealed address, when one is set.
    pub(crate) fn import_sealed(&self) -> Result<Option<Vec<u8>>> {
        let sql = "SELECT url_sealed FROM calendar_sources WHERE id = ?1";
        let row = self
            .store
            .read(|t| t.opt::<(Option<Vec<u8>>,)>(sql, [ICS_IN]))?;
        Ok(row.and_then(|r| r.0))
    }
}
