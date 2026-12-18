//! Form subscribe (W3-06b): parse the posted body, subscribe through double opt-in,
//! queue one confirm mail in the outbox (the drain sends it under its cap).

use lilith_sdk::caps::Ctx;

use super::form::slug_ok;
use super::route::Reply;
use super::subscribe::Subscribed;
use super::urlform::{field, parse};
use super::{ListError, Lists, Source};
use crate::send::{enqueue, Message, Stream};

/// Subscribe from a posted form body: pending + one queued confirm mail. A bad address
/// or unknown list is `Refused` (answered as success); only a store failure is `Failed`.
pub fn signup<H>(
    lists: &Lists<'_>,
    ctx: &Ctx<'_, H>,
    body: &str,
    ip: Option<&str>,
    now_ms: i64,
) -> Reply {
    let f = parse(body);
    let (list, email) = (field(&f, "list"), field(&f, "email"));
    if !slug_ok(list) {
        return Reply::Refused;
    }
    // A confirm already went out recently: answer as a fresh one would, mail nothing.
    match lists.resend_held(ctx, list, email, now_ms) {
        Ok(true) => return Reply::Done,
        Ok(false) => {}
        Err(_) => return Reply::Failed,
    }
    match lists.subscribe(ctx, list, email, (Source::Form, ip), now_ms) {
        Ok(Subscribed::Pending {
            sub_id,
            list_id,
            token,
        }) => match confirm_mail(lists, ctx, email, (sub_id, list_id), &token, now_ms) {
            Ok(()) => Reply::Done,
            Err(_) => Reply::Failed,
        },
        Ok(Subscribed::AlreadyConfirmed { .. }) => Reply::Done,
        Err(ListError::BadAddress | ListError::UnknownList) => Reply::Refused,
        Err(_) => Reply::Failed,
    }
}

fn confirm_mail<H>(
    lists: &Lists<'_>,
    ctx: &Ctx<'_, H>,
    to: &str,
    (sub_id, list_id): (i64, i64),
    token: &str,
    now_ms: i64,
) -> Result<(), lilith_sdk::caps::CapError> {
    let digest = super::token::digest(token);
    let m = Message {
        idem_key: format!(
            "optin:{list_id}:{sub_id}:{}",
            &digest[..16.min(digest.len())]
        ),
        stream: Stream::Transactional,
        to: to.trim().to_string(),
        from: lists.from.clone(),
        subject: "Confirm your subscription".into(),
        text: format!(
            "Confirm your subscription:\n{}/lists/confirm/{token}\n\n\
             If you did not ask for this, ignore this message.",
            lists.base
        ),
        html: None,
        headers: Vec::new(),
        unsub: None,
    };
    enqueue(ctx, lists.sealer, &m, now_ms).map(|_| ())
}
