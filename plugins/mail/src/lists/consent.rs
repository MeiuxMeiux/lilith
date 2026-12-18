//! Append-only consent log and shared lookups (list by slug, subscriber by email).

use lilith_sdk::caps::Ctx;

use super::token::keyed;
use super::{ListError, Lists, Source};
use crate::hooks::suppress::normalize;

const LOOKUP: &str = "mail.lists.lookup";
const IP: &str = "mail.lists.ip";

impl Lists<'_> {
    /// Create a list (no-op if the slug exists); returns its id.
    pub fn ensure_list<H>(
        &self,
        ctx: &Ctx<'_, H>,
        slug: &str,
        name: &str,
        now_ms: i64,
    ) -> Result<i64, ListError> {
        ctx.execute(
            "INSERT INTO mail_lists (slug, name, created_ms) VALUES (?1, ?2, ?3)
             ON CONFLICT (slug) DO NOTHING",
            &[&slug, &name, &now_ms],
        )?;
        self.list_id(ctx, slug)
    }

    pub(crate) fn list_id<H>(&self, ctx: &Ctx<'_, H>, slug: &str) -> Result<i64, ListError> {
        let rows: Vec<(i64,)> = ctx.all("SELECT id FROM mail_lists WHERE slug = ?1", &[&slug])?;
        rows.first().map(|r| r.0).ok_or(ListError::UnknownList)
    }

    /// The keyed lookup hash for `email` (`None` for a bad address).
    pub(crate) fn lookup(&self, email: &str) -> Option<String> {
        let addr = normalize(email)?;
        Some(keyed(self.sealer, LOOKUP, addr.as_bytes()))
    }

    /// Subscriber id for `email`, inserting a sealed row when new. The email itself is
    /// never written; only ciphertext and the keyed lookup hash are.
    pub(crate) fn subscriber<H>(
        &self,
        ctx: &Ctx<'_, H>,
        email: &str,
        now_ms: i64,
    ) -> Result<i64, ListError> {
        let addr = normalize(email).ok_or(ListError::BadAddress)?;
        let lookup = self.lookup(&addr).ok_or(ListError::BadAddress)?;
        let find = "SELECT id FROM mail_subscribers WHERE lookup = ?1";
        let rows: Vec<(i64,)> = ctx.all(find, &[&lookup])?;
        if let Some(r) = rows.first() {
            return Ok(r.0);
        }
        let ct = self.sealer.seal(addr.as_bytes()).map_err(ListError::Seal)?;
        ctx.execute(
            "INSERT INTO mail_subscribers (lookup, email_ct, created_ms) VALUES (?1, ?2, ?3)
             ON CONFLICT (lookup) DO NOTHING",
            &[&lookup, &ct, &now_ms],
        )?;
        let rows: Vec<(i64,)> = ctx.all(find, &[&lookup])?;
        rows.first().map(|r| r.0).ok_or(ListError::BadAddress)
    }

    /// Open a subscriber's sealed email (in memory only).
    pub(crate) fn email<H>(&self, ctx: &Ctx<'_, H>, sub_id: i64) -> Result<String, ListError> {
        let rows: Vec<(Vec<u8>,)> = ctx.all(
            "SELECT email_ct FROM mail_subscribers WHERE id = ?1",
            &[&sub_id],
        )?;
        let ct = rows.into_iter().next().ok_or(ListError::BadToken)?.0;
        self.open(&ct)
    }

    pub(crate) fn open(&self, ct: &[u8]) -> Result<String, ListError> {
        let pt = self.sealer.open(ct).map_err(ListError::Seal)?;
        String::from_utf8(pt).map_err(|_| ListError::Seal("not utf-8".into()))
    }

    /// Append one consent row.
    pub(crate) fn log<H>(
        &self,
        ctx: &Ctx<'_, H>,
        sub_id: i64,
        list_id: Option<i64>,
        action: &str,
        (source, ip): (Source, Option<&str>),
        now_ms: i64,
    ) -> Result<(), ListError> {
        let ip_hash = ip.map(|i| keyed(self.sealer, IP, i.as_bytes())[..32].to_string());
        ctx.execute(
            "INSERT INTO mail_consent (sub_id, list_id, action, source, ip_hash, created_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            &[
                &sub_id,
                &list_id,
                &action,
                &source.as_str(),
                &ip_hash,
                &now_ms,
            ],
        )?;
        Ok(())
    }
}
