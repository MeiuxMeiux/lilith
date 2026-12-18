//! Confirm-mail resend throttle (OH-34). A form re-subscribe of a still-pending address
//! rotates its opt-in token and mails it again; unchecked, anyone could flood a stranger's
//! inbox through our sender. Read-only: the caller skips the subscribe (so the link
//! already mailed stays valid) and answers exactly as it would have.

use lilith_sdk::caps::Ctx;

use super::{ListError, Lists};

/// No second confirm inside this window...
pub const RESEND_WINDOW_MS: i64 = 10 * 60_000;
/// ...and at most this many in a rolling day.
pub const RESEND_PER_DAY: i64 = 3;
const DAY_MS: i64 = 86_400_000;

impl Lists<'_> {
    /// True when `email` is pending on list `slug` and was sent a confirm inside the
    /// window, or already [`RESEND_PER_DAY`] times today. Unknown list, bad or unseen
    /// address and confirmed subscriptions are never held.
    pub fn resend_held<H>(
        &self,
        ctx: &Ctx<'_, H>,
        slug: &str,
        email: &str,
        now_ms: i64,
    ) -> Result<bool, ListError> {
        let Some(lookup) = self.lookup(email) else {
            return Ok(false);
        };
        let rows: Vec<(i64, i64)> = ctx.all(
            "SELECT COUNT(c.id), COALESCE(MAX(c.created_ms), 0)
             FROM mail_subscriptions s
             JOIN mail_lists l ON l.id = s.list_id
             JOIN mail_subscribers u ON u.id = s.sub_id
             LEFT JOIN mail_consent c ON c.sub_id = s.sub_id AND c.list_id = s.list_id
                  AND c.action = 'subscribe' AND c.created_ms > ?3
             WHERE l.slug = ?1 AND u.lookup = ?2 AND s.status = 'pending'",
            &[&slug, &lookup, &(now_ms - DAY_MS)],
        )?;
        let Some(&(sent, last)) = rows.first() else {
            return Ok(false);
        };
        Ok(sent >= RESEND_PER_DAY || (sent > 0 && now_ms - last < RESEND_WINDOW_MS))
    }
}
