//! Export of a subscriber's own data (lists + consent log) by signed link.

use lilith_sdk::caps::Ctx;
use serde_json::json;

use super::token;
use super::{ListError, Lists, Source};

/// One consent log entry as exported (the ip hash is not exported: it is not data the
/// subscriber gave, and it is keyed, so it means nothing outside this install).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsentEntry {
    pub list: Option<String>,
    pub action: String,
    pub source: String,
    pub at_ms: i64,
}

/// A subscriber's own data. Debug never prints the email.
#[derive(Clone, PartialEq, Eq)]
pub struct Export {
    pub email: String,
    /// (list slug, status)
    pub lists: Vec<(String, String)>,
    pub consent: Vec<ConsentEntry>,
}

impl std::fmt::Debug for Export {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Export")
            .field("lists", &self.lists)
            .field("consent", &self.consent)
            .finish_non_exhaustive()
    }
}

impl Export {
    pub fn to_json(&self) -> String {
        let consent: Vec<_> = self
            .consent
            .iter()
            .map(|c| json!({"list": c.list, "action": c.action, "source": c.source, "at_ms": c.at_ms}))
            .collect();
        let lists: Vec<_> = self
            .lists
            .iter()
            .map(|(l, s)| json!({"list": l, "status": s}))
            .collect();
        json!({"email": self.email, "lists": lists, "consent": consent}).to_string()
    }
}

impl Lists<'_> {
    /// The signed export link token for one subscriber.
    pub fn export_token(&self, sub_id: i64) -> String {
        token::export(self.sealer, sub_id)
    }

    /// Verify the signed token and return the subscriber's data; the access itself is
    /// logged (action `export`).
    pub fn export<H>(
        &self,
        ctx: &Ctx<'_, H>,
        signed: &str,
        ip: Option<&str>,
        now_ms: i64,
    ) -> Result<Export, ListError> {
        let sub_id = token::check_export(self.sealer, signed)?;
        let email = self.email(ctx, sub_id)?;
        self.log(ctx, sub_id, None, "export", (Source::Link, ip), now_ms)?;
        let lists: Vec<(String, String)> = ctx.all(
            "SELECT l.slug, m.status FROM mail_subscriptions m
             JOIN mail_lists l ON l.id = m.list_id WHERE m.sub_id = ?1 ORDER BY l.slug",
            &[&sub_id],
        )?;
        let rows: Vec<(Option<String>, String, String, i64)> = ctx.all(
            "SELECT l.slug, c.action, c.source, c.created_ms FROM mail_consent c
             LEFT JOIN mail_lists l ON l.id = c.list_id WHERE c.sub_id = ?1 ORDER BY c.id",
            &[&sub_id],
        )?;
        let consent = rows
            .into_iter()
            .map(|(list, action, source, at_ms)| ConsentEntry {
                list,
                action,
                source,
                at_ms,
            })
            .collect();
        Ok(Export {
            email,
            lists,
            consent,
        })
    }
}
