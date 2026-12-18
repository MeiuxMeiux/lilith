//! Per-member prefs: off, in-site (the default, no row) or in-site+digest. Choosing
//! the digest does not consent to it: [`Notify::confirm_digest`] records the consent
//! flag and when it was confirmed. Without that, nothing is ever queued for a digest.

use lilith_store::{params, Conn};

use super::Notify;
use crate::comments::{Error, Result};

/// How a member wants notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pref {
    Off,
    Site,
    Digest,
}

impl Pref {
    fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Site => "site",
            Self::Digest => "digest",
        }
    }
    fn parse(s: &str) -> Self {
        match s {
            "off" => Self::Off,
            "digest" => Self::Digest,
            _ => Self::Site,
        }
    }
}

/// A member's prefs as stored. `consent_at` is when the digest consent was confirmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prefs {
    pub mode: Pref,
    pub consent: bool,
    pub consent_at: Option<i64>,
}

/// (mode, digest consent) of `member`; no row = in-site, no consent.
pub(super) fn mode_in(c: &Conn<'_>, member: &str) -> Result<(Pref, bool)> {
    let r: Option<(String, i64)> = c.opt(
        "SELECT mode, consent FROM community_notify_prefs WHERE member_id = ?1",
        params![member],
    )?;
    Ok(r.map_or((Pref::Site, false), |(m, k)| (Pref::parse(&m), k == 1)))
}

impl Notify {
    /// The member's own prefs (live member check).
    pub fn prefs(&self, member: &str) -> Result<Prefs> {
        self.member(member)?;
        self.comments.read(|c| {
            let r: Option<(String, i64, Option<i64>)> = c.opt(
                "SELECT mode, consent, consent_at FROM community_notify_prefs
                 WHERE member_id = ?1",
                params![member],
            )?;
            Ok(r.map_or(
                Prefs {
                    mode: Pref::Site,
                    consent: false,
                    consent_at: None,
                },
                |(m, k, at)| Prefs {
                    mode: Pref::parse(&m),
                    consent: k == 1,
                    consent_at: at,
                },
            ))
        })
    }

    /// Set the member's own mode; consent is untouched.
    pub fn set_pref(&self, member: &str, mode: Pref) -> Result<()> {
        self.member(member)?;
        let now = self.comments.now();
        self.comments.write(|c| {
            c.execute(
                "INSERT INTO community_notify_prefs (member_id, mode, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT (member_id) DO UPDATE SET mode = ?2, updated_at = ?3",
                params![member, mode.as_str(), now],
            )?;
            Ok(())
        })
    }

    /// The member confirms digest consent (host-wired to the confirmation step);
    /// stores the flag and the time. Only the member themself, checked live.
    pub fn confirm_digest(&self, member: &str) -> Result<()> {
        self.consent(member, true)
    }

    /// The member withdraws digest consent; pending digest items stop going out.
    pub fn withdraw_digest(&self, member: &str) -> Result<()> {
        self.consent(member, false)
    }

    fn consent(&self, member: &str, yes: bool) -> Result<()> {
        self.member(member)?;
        let now = self.comments.now();
        let at = yes.then_some(now);
        self.comments.write(|c| {
            c.execute(
                "INSERT INTO community_notify_prefs
                 (member_id, mode, consent, consent_at, updated_at)
                 VALUES (?1, 'site', ?2, ?3, ?4)
                 ON CONFLICT (member_id) DO UPDATE
                 SET consent = ?2, consent_at = COALESCE(?3, consent_at), updated_at = ?4",
                params![member, i64::from(yes), at, now],
            )
            .map_err(Error::from)?;
            Ok(())
        })
    }
}
