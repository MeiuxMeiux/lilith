//! The mailbox admin operations behind the admin pipeline ([`crate::admin::handle`]:
//! session, CSRF on writes, live role check), then narrowed per address by
//! [`super::scope`]. Reply and compose only enqueue: the drain sends, and while test
//! mode is on it holds every recipient that is not allowlisted.

use lilith_sdk::caps::{CapError, Ctx};
use serde_json::{json, Value};

use super::{addrs, outbound, scope, view};
use crate::admin::{Admin, Op, Reply};
use crate::send::answer::{self, Outcome, Refused};
use crate::send::from;

/// Longest reply or compose text, in characters.
pub const TEXT_MAX: usize = 20_000;

fn s<'v>(b: &'v Value, k: &str) -> &'v str {
    b[k].as_str().unwrap_or_default()
}

/// Serve one `Op::Box*` for principal `who` (`full`: may see whole addresses).
pub fn run<H>(
    admin: &Admin<'_>,
    ctx: &Ctx<'_, H>,
    op: Op,
    (who, full): (&str, bool),
    body: Option<Value>,
    now_ms: i64,
) -> Result<Reply, CapError> {
    let Some(b) = body else {
        return Ok(Reply::bad("bad_json"));
    };
    outbound::seed_domain(ctx, &admin.domain, now_ms)?;
    let read = scope::addresses(ctx, who, scope::READ)?;
    let read = read.as_deref();
    if s(&b, "text").chars().count() > TEXT_MAX {
        return Ok(Reply::unprocessable("too_long", Value::Null));
    }
    let (idem, text) = (s(&b, "idem_key"), s(&b, "text"));
    match op {
        Op::BoxAddresses => addrs::list(ctx, read, full),
        Op::BoxAddressCreate => addrs::create(ctx, &b, now_ms),
        Op::BoxAddressUpdate(n) => addrs::update(ctx, n, &b, now_ms),
        Op::BoxForwardAdd(n) => addrs::forward(ctx, n, &b, now_ms),
        Op::BoxThreads { address, before } => view::threads(ctx, read, (address, before), full),
        Op::BoxThread(n) => view::thread(ctx, read, n, full),
        Op::BoxReply(n) if !view::visible(ctx, read, n)? => Ok(Reply::not_found()),
        Op::BoxReply(n) => {
            let r = answer::reply(ctx, admin.sealer, (who, n), (idem, text), now_ms);
            queued(ctx, r)
        }
        Op::BoxCompose => {
            let a = b["address_id"].as_i64().unwrap_or(0);
            let to = (s(&b, "to"), s(&b, "subject"));
            let r = answer::compose(ctx, admin.sealer, (who, a), to, (idem, text), now_ms)?;
            if let (Ok(q), Some(sender)) = (&r, from::of(ctx, a)?) {
                outbound::keep(ctx, &sender, q.id, (to.0, to.1, text), now_ms)?;
            }
            queued(ctx, Ok(r))
        }
        _ => Ok(Reply::not_found()),
    }
}

/// `{id, status, reason}` of the queued outbox row, or the refusal.
fn queued<H>(ctx: &Ctx<'_, H>, r: Outcome) -> Result<Reply, CapError> {
    let q = match r? {
        Ok(q) => q,
        Err(Refused::Scope) => return Ok(Reply::forbidden("scope")),
        Err(Refused::NotFound) => return Ok(Reply::not_found()),
        Err(Refused::NoSender) => return Ok(Reply::unprocessable("no_sender", Value::Null)),
        Err(Refused::BadInput) => return Ok(Reply::unprocessable("bad_input", Value::Null)),
    };
    let row: Vec<(String, Option<String>)> = ctx.all(
        "SELECT status, last_error FROM mail_outbox WHERE id = ?1",
        &[&q.id],
    )?;
    let (status, reason) = row.into_iter().next().unwrap_or_default();
    Ok(Reply::ok(
        json!({ "id": q.id, "status": status, "reason": reason }),
    ))
}
