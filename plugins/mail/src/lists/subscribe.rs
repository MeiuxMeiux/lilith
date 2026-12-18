//! Subscribe (pending + opt-in token), confirm, and token unsubscribe.

use lilith_sdk::caps::Ctx;

use super::token::{self, digest};
use super::{ListError, Lists, Source};

/// Result of a subscribe call.
#[derive(Clone, PartialEq, Eq)]
pub enum Subscribed {
    /// New or renewed pending subscription. `token` goes into the confirm link ONCE; only
    /// its hash is stored, and any earlier token for this subscription stops working.
    Pending {
        sub_id: i64,
        list_id: i64,
        token: String,
    },
    /// Already confirmed: nothing changed, no mail needed.
    AlreadyConfirmed { sub_id: i64, list_id: i64 },
}

impl std::fmt::Debug for Subscribed {
    // The opt-in token is never printed.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pending { sub_id, .. } => write!(f, "Pending(sub {sub_id})"),
            Self::AlreadyConfirmed { sub_id, .. } => write!(f, "AlreadyConfirmed(sub {sub_id})"),
        }
    }
}

type Row = (i64, String, Option<i64>, Option<i64>);

impl Lists<'_> {
    /// Subscribe `email` to list `slug`: pending until the opt-in token is confirmed.
    pub fn subscribe<H>(
        &self,
        ctx: &Ctx<'_, H>,
        slug: &str,
        email: &str,
        from: (Source, Option<&str>),
        now_ms: i64,
    ) -> Result<Subscribed, ListError> {
        let list_id = self.list_id(ctx, slug)?;
        let sub_id = self.subscriber(ctx, email, now_ms)?;
        let rows: Vec<(String,)> = ctx.all(
            "SELECT status FROM mail_subscriptions WHERE list_id = ?1 AND sub_id = ?2",
            &[&list_id, &sub_id],
        )?;
        if rows.first().is_some_and(|r| r.0 == "confirmed") {
            return Ok(Subscribed::AlreadyConfirmed { sub_id, list_id });
        }
        let tok = token::random()?;
        let (hash, exp) = (digest(&tok), now_ms + self.ttl_ms);
        ctx.execute(
            "INSERT INTO mail_subscriptions
             (list_id, sub_id, status, optin_hash, optin_exp_ms, optin_used_ms, updated_ms)
             VALUES (?1, ?2, 'pending', ?3, ?4, NULL, ?5)
             ON CONFLICT (list_id, sub_id) DO UPDATE SET status = 'pending',
             optin_hash = excluded.optin_hash, optin_exp_ms = excluded.optin_exp_ms,
             optin_used_ms = NULL, updated_ms = excluded.updated_ms",
            &[&list_id, &sub_id, &hash, &exp, &now_ms],
        )?;
        self.log(ctx, sub_id, Some(list_id), "subscribe", from, now_ms)?;
        Ok(Subscribed::Pending {
            sub_id,
            list_id,
            token: tok,
        })
    }

    /// Confirm an opt-in token -> (sub_id, list_id). Unknown/replaced, used or expired
    /// tokens are refused and change nothing.
    pub fn confirm<H>(
        &self,
        ctx: &Ctx<'_, H>,
        opt_in: &str,
        ip: Option<&str>,
        now_ms: i64,
    ) -> Result<(i64, i64), ListError> {
        let rows: Vec<Row> = ctx.all(
            "SELECT id, status, optin_exp_ms, optin_used_ms FROM mail_subscriptions
             WHERE optin_hash = ?1",
            &[&digest(opt_in)],
        )?;
        let (id, status, exp, used) = rows.into_iter().next().ok_or(ListError::BadToken)?;
        if used.is_some() || status != "pending" {
            return Err(ListError::Used);
        }
        if exp.is_none_or(|e| now_ms >= e) {
            return Err(ListError::Expired);
        }
        let n = ctx.execute(
            "UPDATE mail_subscriptions SET status = 'confirmed', optin_used_ms = ?2,
             updated_ms = ?2 WHERE id = ?1 AND status = 'pending' AND optin_used_ms IS NULL",
            &[&id, &now_ms],
        )?;
        if n != 1 {
            return Err(ListError::Used);
        }
        let ids: Vec<(i64, i64)> = ctx.all(
            "SELECT sub_id, list_id FROM mail_subscriptions WHERE id = ?1",
            &[&id],
        )?;
        let (sub_id, list_id) = ids[0];
        self.log(
            ctx,
            sub_id,
            Some(list_id),
            "confirm",
            (Source::Link, ip),
            now_ms,
        )?;
        Ok((sub_id, list_id))
    }

    /// Signed one-click unsubscribe. No session needed. Returns true when the status
    /// changed, false when it was already unsubscribed (no row written: a no-op).
    pub fn unsubscribe<H>(
        &self,
        ctx: &Ctx<'_, H>,
        signed: &str,
        from: (Source, Option<&str>),
        now_ms: i64,
    ) -> Result<bool, ListError> {
        let (sub_id, list_id) = token::check_unsubscribe(self.sealer, signed)?;
        let rows: Vec<(String,)> = ctx.all(
            "SELECT status FROM mail_subscriptions WHERE sub_id = ?1 AND list_id = ?2",
            &[&sub_id, &list_id],
        )?;
        let status = rows.into_iter().next().ok_or(ListError::BadToken)?.0;
        if status == "unsubscribed" {
            return Ok(false);
        }
        let n = ctx.execute(
            "UPDATE mail_subscriptions SET status = 'unsubscribed', updated_ms = ?3
             WHERE sub_id = ?1 AND list_id = ?2 AND status != 'unsubscribed'",
            &[&sub_id, &list_id, &now_ms],
        )?;
        if n == 1 {
            self.log(ctx, sub_id, Some(list_id), "unsubscribe", from, now_ms)?;
        }
        Ok(n == 1)
    }

    /// The signed unsubscribe token for one subscription (goes into list mail).
    pub fn unsubscribe_token(&self, sub_id: i64, list_id: i64) -> String {
        token::unsubscribe(self.sealer, sub_id, list_id)
    }
}
