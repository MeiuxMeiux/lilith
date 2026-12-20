//! The authorization pipeline every admin call passes, then dispatch.
//!
//! Order: signed in (401) -> CSRF on mutating calls (403) -> agents never send
//! broadcasts (403) -> live RBAC permission (403) -> the operation.

use lilith_sdk::caps::Ctx;
use serde_json::Value;

use super::{broadcast, compose, deliver, inbox, me, preview, test_mode};
use super::{Admin, Call, Gate, Op, Reply, Who};

/// Serve one admin call for the caller the [`Gate`] resolves.
pub fn handle<H>(
    admin: &Admin<'_>,
    ctx: &Ctx<'_, H>,
    gate: &dyn Gate,
    call: &Call,
    now_ms: i64,
) -> Reply {
    let who = gate.who(&call.head);
    if let Some(refused) = refuse(gate, &who, call.op) {
        return refused;
    }
    let body = || -> Option<Value> {
        if call.body.is_empty() {
            return Some(Value::Null);
        }
        serde_json::from_slice(&call.body).ok()
    };
    let addresses = gate.can(&who, super::PERM_ADDRESSES);
    let id = match &who {
        Who::User { id, .. } | Who::Agent { id } => id.as_str(),
        Who::Nobody => "",
    };
    let scope = match crate::boxes::scope::addresses(ctx, id, crate::boxes::scope::READ) {
        Ok(s) => s,
        Err(_) => return Reply::failed(),
    };
    let seen = (addresses, scope.as_deref());
    let r = match call.op {
        Op::InboxList { before } => inbox::list(ctx, before, seen),
        Op::InboxRead(n) => inbox::read(ctx, n, seen),
        Op::Outbox => inbox::outbox(admin, ctx, addresses),
        Op::Deliverability => Ok(deliver::checklist(&admin.domain)),
        Op::Compose => match body() {
            Some(b) => compose::compose(admin, ctx, &b, now_ms),
            None => Ok(Reply::bad("bad_json")),
        },
        Op::Templates => Ok(preview::list(admin)),
        Op::Preview => match body() {
            Some(b) => Ok(preview::preview(admin, &b)),
            None => Ok(Reply::bad("bad_json")),
        },
        Op::BroadcastCreate => match body() {
            Some(b) => broadcast::create(admin, ctx, &b, id, now_ms),
            None => Ok(Reply::bad("bad_json")),
        },
        Op::DryRun(n) => broadcast::dry_run(admin, ctx, gate, n),
        Op::BroadcastSend(n) => {
            let stepped_up = matches!(
                who,
                Who::User {
                    stepped_up: true,
                    ..
                }
            );
            broadcast::send(admin, ctx, gate, (n, id, stepped_up), now_ms)
        }
        Op::NotifyMe | Op::NotifyKind(_) | Op::NotifyDigest => {
            me::run(ctx, (id, me::role(gate, &who)), call.op, body(), now_ms)
        }
        Op::TestMode => test_mode::get_state(ctx),
        Op::TestModeSet => {
            let owner = gate.can(&who, test_mode::PERM);
            test_mode::put(ctx, (id, owner), body(), now_ms)
        }
        op => crate::boxes::api::run(admin, ctx, op, (id, addresses), body(), now_ms),
    };
    r.unwrap_or_else(|_| Reply::failed())
}

/// The refusal for `who` calling `op`, if any.
fn refuse(gate: &dyn Gate, who: &Who, op: Op) -> Option<Reply> {
    match who {
        Who::Nobody => return Some(Reply::sign_in()),
        Who::User { csrf_ok: false, .. } if op.mutating() => {
            return Some(Reply::forbidden("csrf"));
        }
        Who::Agent { .. } if matches!(op, Op::BroadcastSend(_)) => {
            return Some(Reply::forbidden("agents_cannot_broadcast"));
        }
        Who::Agent { .. } if op.personal() || matches!(op, Op::TestMode | Op::TestModeSet) => {
            return Some(Reply::forbidden("users_only"));
        }
        _ => {}
    }
    if op.personal() {
        return None;
    }
    (!gate.can(who, op.perm())).then(|| Reply::forbidden("permission"))
}
