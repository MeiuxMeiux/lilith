//! The outbox: one row per message, unique idempotency key, never deleted.
//! Every statement goes through the plugin's capability `Ctx` (own tables only).
//! The recipient is written only sealed + keyed hash (`to_addr` is ''), see [`crate::addr`].

use lilith_sdk::caps::{CapError, Ctx};

pub use super::headers::Unsub;
pub use super::load::{claim, Claimed};
pub use super::query::{sent_since, status};
use super::{headers, Status, Stream};
use crate::addr;
use crate::lists::Sealer;

/// A message to queue. `idem_key` makes enqueue idempotent: the same key sends once.
#[derive(Clone, PartialEq, Eq)]
pub struct Message {
    pub idem_key: String,
    pub stream: Stream,
    pub to: String,
    pub from: String,
    pub subject: String,
    pub text: String,
    pub html: Option<String>,
    /// Extra headers (allowlisted: [`headers::STORED`]).
    pub headers: Vec<(String, String)>,
    /// One-click unsubscribe reference; `List-Unsubscribe` is rebuilt at send.
    pub unsub: Option<Unsub>,
}

impl std::fmt::Debug for Message {
    // The recipient is never printed.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Message")
            .field("idem_key", &self.idem_key)
            .field("stream", &self.stream)
            .finish_non_exhaustive()
    }
}

/// Enqueue result: the row id, and whether this call created it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Enqueued {
    pub id: i64,
    pub created: bool,
}

/// Queue `m` unless its idempotency key is already in the outbox (any status).
/// Refuses a header that is not allowlisted or carries CR/LF.
pub fn enqueue<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    m: &Message,
    now_ms: i64,
) -> Result<Enqueued, CapError> {
    insert(ctx, s, m, (Status::Queued, None), now_ms)
}

/// Insert `m` with an initial status (queued, or held with a reason). Idempotent.
pub fn insert<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    m: &Message,
    (status, why): (Status, Option<&str>),
    now_ms: i64,
) -> Result<Enqueued, CapError> {
    addr::check_from(&m.from)?;
    let hjson = headers::encode(&m.headers, m.unsub.as_ref())?;
    let (ct, hash) = addr::seal(s, &m.to)?;
    let u = m.unsub.as_ref();
    let n = ctx.execute(
        "INSERT INTO mail_outbox (idem_key, stream, to_addr, to_sealed, to_hash, from_addr,
            subject, text_body, html_body, headers_json, unsub_base, unsub_sub, unsub_list,
            status, last_error, created_ms, updated_ms)
         VALUES (?1, ?2, '', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?15)
         ON CONFLICT (idem_key) DO NOTHING",
        &[
            &m.idem_key,
            &m.stream.as_str(),
            &ct,
            &hash,
            &m.from,
            &m.subject,
            &m.text,
            &m.html,
            &hjson,
            &u.map(|u| u.base.clone()),
            &u.map(|u| u.sub_id),
            &u.map(|u| u.list_id),
            &status.as_str(),
            &why,
            &now_ms,
        ],
    )?;
    let rows: Vec<(i64,)> = ctx.all(
        "SELECT id FROM mail_outbox WHERE idem_key = ?1",
        &[&m.idem_key],
    )?;
    let id = rows.first().map_or(0, |r| r.0);
    Ok(Enqueued {
        id,
        created: n == 1,
    })
}

/// Final or retry status for a claimed row. `sent_ms` is set only for `Sent`.
pub fn finish<H>(
    ctx: &Ctx<'_, H>,
    id: i64,
    status: Status,
    detail: Option<&str>,
    now_ms: i64,
) -> Result<(), CapError> {
    let (provider, error) = match status {
        Status::Sent => (detail, None),
        _ => (None, detail),
    };
    let sent = (status == Status::Sent).then_some(now_ms);
    ctx.execute(
        "UPDATE mail_outbox SET status = ?2, provider_id = COALESCE(?3, provider_id),
            last_error = ?4, sent_ms = COALESCE(?5, sent_ms), updated_ms = ?6
         WHERE id = ?1 AND status = 'sending'",
        &[&id, &status.as_str(), &provider, &error, &sent, &now_ms],
    )?;
    Ok(())
}
