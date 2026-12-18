//! Broadcast selection: confirmed AND not unsubscribed AND not suppressed, each with
//! RFC 8058 one-click unsubscribe headers.

use lilith_sdk::caps::Ctx;

use super::{ListError, Lists};
use crate::hooks::suppress::is_suppressed;
use crate::send::Unsub;

/// Route (under the plugin mount) a `List-Unsubscribe` URL points at.
pub const UNSUB_PATH: &str = "/lists/unsubscribe/";

/// One broadcast recipient. The email is opened in memory only and never printed.
#[derive(Clone, PartialEq, Eq)]
pub struct Recipient {
    pub sub_id: i64,
    pub email: String,
    /// `List-Unsubscribe` and `List-Unsubscribe-Post`, for every list mail.
    pub headers: Vec<(&'static str, String)>,
    /// What the outbox stores instead of the token: set it as `Message::unsub`.
    pub unsub: Unsub,
}

impl std::fmt::Debug for Recipient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recipient")
            .field("sub_id", &self.sub_id)
            .finish_non_exhaustive()
    }
}

impl Lists<'_> {
    /// RFC 8058 headers for one subscription. `base` is the absolute plugin mount URL
    /// from config (e.g. `https://nocturne.example/p/mail`), never from a request.
    pub fn list_headers(
        &self,
        base: &str,
        sub_id: i64,
        list_id: i64,
    ) -> Vec<(&'static str, String)> {
        let url = format!(
            "{}{UNSUB_PATH}{}",
            base.trim_end_matches('/'),
            self.unsubscribe_token(sub_id, list_id)
        );
        vec![
            ("List-Unsubscribe", format!("<{url}>")),
            ("List-Unsubscribe-Post", "List-Unsubscribe=One-Click".into()),
        ]
    }

    /// Everyone a broadcast to `slug` may reach. Pending and unsubscribed rows are never
    /// selected; a suppressed address is skipped even when confirmed.
    pub fn recipients<H>(
        &self,
        ctx: &Ctx<'_, H>,
        slug: &str,
        base: &str,
    ) -> Result<Vec<Recipient>, ListError> {
        let list_id = self.list_id(ctx, slug)?;
        let rows: Vec<(i64, Vec<u8>)> = ctx.all(
            "SELECT s.id, s.email_ct FROM mail_subscriptions m
             JOIN mail_subscribers s ON s.id = m.sub_id
             WHERE m.list_id = ?1 AND m.status = 'confirmed' ORDER BY s.id",
            &[&list_id],
        )?;
        let mut out = Vec::with_capacity(rows.len());
        for (sub_id, ct) in rows {
            let email = self.open(&ct)?;
            if is_suppressed(ctx, self.sealer, &email)? {
                continue;
            }
            out.push(Recipient {
                sub_id,
                email,
                headers: self.list_headers(base, sub_id, list_id),
                unsub: Unsub {
                    base: base.trim_end_matches('/').to_string(),
                    sub_id,
                    list_id,
                },
            });
        }
        Ok(out)
    }
}
