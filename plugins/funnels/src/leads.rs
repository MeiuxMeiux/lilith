//! The lead store. The address is sealed by the host vault; a keyed MAC of the
//! normalised address refuses duplicates per funnel; lists only ever show the mask.

use crate::book::{event, new_id, Book};
use crate::error::{invalid, Error, Result};
use crate::model::LeadStatus;

/// MAC domain for duplicate detection (separate from assignment).
pub const DOMAIN: &str = "funnels.lead";

/// A lead as lists show it: masked address, never the sealed bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lead {
    pub id: String,
    pub variant: Option<String>,
    pub masked: String,
    pub status: LeadStatus,
}

/// Trimmed, lowercased; one `@` with text on both sides, a dot in the domain.
pub fn normalise(email: &str) -> Option<String> {
    let e = email.trim().to_lowercase();
    let (user, host) = e.split_once('@')?;
    let ok = !user.is_empty()
        && host.contains('.')
        && !host.contains('@')
        && e.len() <= 254
        && !e.chars().any(|c| c.is_whitespace() || c.is_control());
    ok.then_some(e)
}

/// `a***@example.test`: first character, stars, domain.
pub fn mask(email: &str) -> String {
    let (user, host) = email.split_once('@').unwrap_or((email, ""));
    let first: String = user.chars().take(1).collect();
    format!("{first}***@{host}")
}

impl Book {
    /// Store a sign-up. A second sign-up with the same address on the same funnel is
    /// [`Error::Duplicate`]; `consent` must be the text shown to the visitor.
    pub fn add_lead(
        &self,
        funnel: &str,
        variant: Option<&str>,
        email: &str,
        consent: &str,
    ) -> Result<String> {
        let Some(e) = normalise(email) else {
            return invalid("email");
        };
        if consent.trim().is_empty() || consent.len() > 2000 {
            return invalid("consent");
        }
        let mac = self.sealer.mac(DOMAIN, e.as_bytes()).map_err(Error::Seal)?;
        let sealed = self.sealer.seal(e.as_bytes()).map_err(Error::Seal)?;
        let (id, at) = (new_id()?, (self.now)());
        let n = self.store.write(|c| {
            c.execute(
                "INSERT INTO funnels_leads (id, funnel_id, variant_id, email_sealed, email_mac, \
                 email_masked, consent, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8) ON CONFLICT (funnel_id, email_mac) DO NOTHING",
                (&id, funnel, variant, &sealed, &mac[..], mask(&e), consent.trim(), at),
            )
        })?;
        if n == 0 {
            Err(Error::Duplicate)
        } else {
            Ok(id)
        }
    }

    /// A funnel's leads, newest first, masked.
    pub fn leads(&self, funnel: &str) -> Result<Vec<Lead>> {
        let q = "SELECT id, variant_id, email_masked, status FROM funnels_leads \
                 WHERE funnel_id = ?1 ORDER BY created_at DESC, rowid DESC";
        type Row = (String, Option<String>, String, String);
        let rows = self.store.read(|c| c.all::<Row>(q, [funnel]))?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, variant, masked, s)| {
                let status = LeadStatus::parse(&s)?;
                Some(Lead {
                    id,
                    variant,
                    masked,
                    status,
                })
            })
            .collect())
    }

    /// The consent text a lead agreed to, and when (ms).
    pub fn consent(&self, lead: &str) -> Result<(String, i64)> {
        let q = "SELECT consent, created_at FROM funnels_leads WHERE id = ?1";
        Ok(self.store.read(|c| c.one::<(String, i64)>(q, [lead]))?)
    }

    /// Move a lead's status, audited.
    pub fn set_status(&self, actor: &str, lead: &str, status: LeadStatus) -> Result<()> {
        let at = (self.now)();
        let n = self.store.write_audited(|c| {
            let n = c.execute(
                "UPDATE funnels_leads SET status = ?2, updated_at = ?3 WHERE id = ?1",
                (lead, status.as_str(), at),
            )?;
            Ok((
                n,
                (n > 0)
                    .then(|| event(actor, "funnels.lead", lead))
                    .flatten(),
            ))
        })?;
        if n == 0 {
            Err(Error::NotFound)
        } else {
            Ok(())
        }
    }

    /// The full address for the host's mail subscribe (never for a list view).
    pub fn reveal(&self, lead: &str) -> Result<String> {
        let q = "SELECT email_sealed FROM funnels_leads WHERE id = ?1";
        let (sealed,) = self.store.read(|c| c.one::<(Vec<u8>,)>(q, [lead]))?;
        let plain = self.sealer.open(&sealed).map_err(Error::Seal)?;
        String::from_utf8(plain).map_err(|_| Error::Seal("not utf-8".into()))
    }
}
