//! Broadcasts: draft for a list, dry-run count + cost estimate, send = enqueue.
//!
//! Recipients are [`Lists::recipients`]: confirmed AND not unsubscribed AND not
//! suppressed. Send refuses (nothing enqueued) when spend + estimate would pass the
//! `mail:broadcast` cap: without a fresh step-up the answer is 401 `step_up_required` +
//! `WWW-Authenticate: StepUp` (kernel convention), with one it is 403 `cap_exceeded`. Either way only the owner can raise the cap (ledger, K1-08b).
//! Draft bodies are plain text (never raw user HTML).

use lilith_sdk::caps::{CapError, Ctx};
use serde_json::{json, Value};

use super::plan::{list_err, plan};
use super::{Admin, Gate, Reply};
use crate::lists::{ListError, Lists};
use crate::send::{enqueue, Message, Stream};

pub fn create<H>(
    admin: &Admin<'_>,
    ctx: &Ctx<'_, H>,
    b: &Value,
    by: &str,
    now_ms: i64,
) -> Result<Reply, CapError> {
    let get = |k: &str, cap: usize| {
        b[k].as_str()
            .filter(|s| !s.trim().is_empty() && s.len() <= cap)
    };
    let (Some(list), Some(subject), Some(text)) =
        (get("list", 64), get("subject", 320), get("text", 64 * 1024))
    else {
        return Ok(Reply::bad("list_subject_text_required"));
    };
    if subject.chars().any(char::is_control) {
        return Ok(Reply::bad("bad_subject"));
    }
    match Lists::new(admin.sealer).list_id(ctx, list) {
        Ok(_) => {}
        Err(ListError::UnknownList) => return Ok(Reply::bad("unknown_list")),
        Err(e) => return Err(list_err(e)),
    }
    ctx.execute(
        "INSERT INTO mail_broadcasts (list_slug, subject, text_body, status, created_by,
            created_ms, updated_ms) VALUES (?1, ?2, ?3, 'draft', ?4, ?5, ?5)",
        &[&list, &subject, &text, &by, &now_ms],
    )?;
    let rows: Vec<(i64,)> = ctx.all("SELECT max(id) FROM mail_broadcasts", &[])?;
    let id = rows.first().map_or(0, |r| r.0);
    Ok(Reply::ok(json!({ "id": id, "status": "draft" })))
}

type Draft = (String, String, String, String);

fn draft<H>(ctx: &Ctx<'_, H>, id: i64) -> Result<Option<Draft>, CapError> {
    let rows: Vec<Draft> = ctx.all(
        "SELECT list_slug, subject, text_body, status FROM mail_broadcasts WHERE id = ?1",
        &[&id],
    )?;
    Ok(rows.into_iter().next())
}

pub fn dry_run<H>(
    admin: &Admin<'_>,
    ctx: &Ctx<'_, H>,
    gate: &dyn Gate,
    id: i64,
) -> Result<Reply, CapError> {
    let Some((slug, ..)) = draft(ctx, id)? else {
        return Ok(Reply::not_found());
    };
    Ok(Reply::ok(plan(admin, ctx, gate, &slug)?.facts()))
}

/// `who` = (broadcast id, caller id, stepped up within 5 minutes).
pub fn send<H>(
    admin: &Admin<'_>,
    ctx: &Ctx<'_, H>,
    gate: &dyn Gate,
    (id, by, stepped_up): (i64, &str, bool),
    now_ms: i64,
) -> Result<Reply, CapError> {
    let Some((slug, subject, text, status)) = draft(ctx, id)? else {
        return Ok(Reply::not_found());
    };
    if status != "draft" {
        return Ok(Reply::err(409, "already_queued", Value::Null));
    }
    let p = plan(admin, ctx, gate, &slug)?;
    if p.over_cap() {
        return Ok(if stepped_up {
            Reply::err(403, "cap_exceeded", p.facts())
        } else {
            Reply::step_up(p.facts())
        });
    }
    for r in &p.to {
        let m = Message {
            idem_key: format!("bcast:{id}:{}", r.sub_id),
            stream: Stream::Broadcast,
            to: r.email.clone(),
            from: admin.from.clone(),
            subject: subject.clone(),
            text: text.clone(),
            html: None,
            headers: Vec::new(),
            unsub: Some(r.unsub.clone()),
        };
        enqueue(ctx, admin.sealer, &m, now_ms)?;
    }
    let n = p.to.len() as i64;
    ctx.execute(
        "UPDATE mail_broadcasts SET status = 'queued', queued_by = ?2, queued_count = ?3,
            updated_ms = ?4 WHERE id = ?1 AND status = 'draft'",
        &[&id, &by, &n, &now_ms],
    )?;
    Ok(Reply::ok(
        json!({ "id": id, "status": "queued", "queued": n }),
    ))
}
