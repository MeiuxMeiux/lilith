//! Claim (queued -> sending) and load one outbox row. The recipient stays sealed in the
//! [`Claimed`] row; the drain opens it into zeroizing memory right before the send.

use lilith_sdk::caps::{CapError, Ctx};
use zeroize::Zeroizing;

use super::headers::{self, Unsub};
use super::outbox::Message;
use super::Stream;
use crate::addr;
use crate::lists::Sealer;

/// A claimed row, now `sending`. `message.to` is empty unless the row predates sealing
/// and the backfill has not reached it yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claimed {
    pub id: i64,
    pub attempts: i64,
    pub message: Message,
    to_sealed: Option<Vec<u8>>,
}

impl Claimed {
    /// The recipient, opened in memory only.
    pub fn open_to(&self, s: &dyn Sealer) -> Result<Zeroizing<String>, CapError> {
        match &self.to_sealed {
            Some(ct) => addr::open(s, ct),
            None if !self.message.to.is_empty() => Ok(Zeroizing::new(self.message.to.clone())),
            None => Err(CapError::Backend("outbox row has no recipient".into())),
        }
    }
}

/// Claim the oldest queued row (queued -> sending, attempts + 1). `None` when empty.
pub fn claim<H>(ctx: &Ctx<'_, H>, now_ms: i64) -> Result<Option<Claimed>, CapError> {
    loop {
        let next: Vec<(i64,)> = ctx.all(
            "SELECT id FROM mail_outbox WHERE status = 'queued' ORDER BY id LIMIT 1",
            &[],
        )?;
        let Some(&(id,)) = next.first() else {
            return Ok(None);
        };
        let won = ctx.execute(
            "UPDATE mail_outbox SET status = 'sending', attempts = attempts + 1,
                updated_ms = ?2 WHERE id = ?1 AND status = 'queued'",
            &[&id, &now_ms],
        )?;
        if won == 1 {
            return load(ctx, id).map(Some);
        }
    }
}

type Head = (String, String, i64, Option<String>);
type Body = (String, String, String, String);
type Extra = (Option<Vec<u8>>, Option<String>, Option<String>);
type Ref = (Option<i64>, Option<i64>);

fn load<H>(ctx: &Ctx<'_, H>, id: i64) -> Result<Claimed, CapError> {
    let gone = || CapError::Backend(format!("outbox row {id} vanished"));
    let a: Vec<Head> = ctx.all(
        "SELECT idem_key, stream, attempts, html_body FROM mail_outbox WHERE id = ?1",
        &[&id],
    )?;
    let b: Vec<Body> = ctx.all(
        "SELECT to_addr, from_addr, subject, text_body FROM mail_outbox WHERE id = ?1",
        &[&id],
    )?;
    let c: Vec<Extra> = ctx.all(
        "SELECT to_sealed, headers_json, unsub_base FROM mail_outbox WHERE id = ?1",
        &[&id],
    )?;
    let d: Vec<Ref> = ctx.all(
        "SELECT unsub_sub, unsub_list FROM mail_outbox WHERE id = ?1",
        &[&id],
    )?;
    let (idem_key, stream, attempts, html) = a.into_iter().next().ok_or_else(gone)?;
    let (to, from, subject, text) = b.into_iter().next().ok_or_else(gone)?;
    let (to_sealed, hjson, base) = c.into_iter().next().ok_or_else(gone)?;
    let (sub, list) = d.into_iter().next().ok_or_else(gone)?;
    let stream = Stream::parse(&stream)
        .ok_or_else(|| CapError::Backend(format!("outbox row {id}: bad stream")))?;
    let unsub = match (base, sub, list) {
        (Some(base), Some(sub_id), Some(list_id)) => Some(Unsub {
            base,
            sub_id,
            list_id,
        }),
        _ => None,
    };
    let message = Message {
        idem_key,
        stream,
        to,
        from,
        subject,
        text,
        html,
        headers: headers::decode(hjson.as_deref()),
        unsub,
    };
    Ok(Claimed {
        id,
        attempts,
        message,
        to_sealed,
    })
}
