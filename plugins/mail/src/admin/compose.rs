//! Compose one transactional mail into the outbox.
//!
//! Body: `{"idem_key", "to", "subject", "text"}` or `{"idem_key", "to", "template",
//! "vars": {..}, "theme": "dark"|"light"}`. The key makes it idempotent; a suppressed
//! address is held by the 0002/0004 triggers (status `held`, `last_error` = suppressed).

use std::collections::BTreeMap;

use lilith_sdk::caps::{CapError, Ctx};
use serde_json::{json, Value};

use super::{Admin, Reply};
use crate::send::{enqueue, Message, Stream};
use crate::templates::{queue, Envelope, Queued, Theme};

/// Longest accepted idempotency key, address and subject.
const SHORT: usize = 320;
/// Longest accepted plain text body.
const TEXT: usize = 64 * 1024;

fn field<'v>(b: &'v Value, k: &str, cap: usize) -> Option<&'v str> {
    b[k].as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= cap)
}

/// A plausible single address: one `@`, no whitespace or control characters.
fn valid_to(to: &str) -> bool {
    to.matches('@').count() == 1
        && !to.starts_with('@')
        && !to.ends_with('@')
        && !to.chars().any(|c| c.is_whitespace() || c.is_control())
}

pub fn compose<H>(
    admin: &Admin<'_>,
    ctx: &Ctx<'_, H>,
    b: &Value,
    now_ms: i64,
) -> Result<Reply, CapError> {
    let (Some(key), Some(to)) = (field(b, "idem_key", SHORT), field(b, "to", SHORT)) else {
        return Ok(Reply::bad("idem_key_and_to_required"));
    };
    if !valid_to(to) {
        return Ok(Reply::bad("bad_address"));
    }
    let key = format!("admin:{key}");
    let (id, created) = if let Some(template) = field(b, "template", SHORT) {
        let Some(mailer) = admin.mailer else {
            return Ok(Reply::bad("templates_unavailable"));
        };
        let vars: BTreeMap<String, String> = match b["vars"].as_object() {
            Some(o) => o
                .iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect(),
            None => BTreeMap::new(),
        };
        let theme = match b["theme"].as_str() {
            Some("light") => Theme::Light,
            _ => Theme::Dark,
        };
        let env = Envelope {
            idem_key: key.clone(),
            stream: Stream::Transactional,
            to: to.into(),
            from: admin.from.clone(),
            theme,
        };
        match queue(ctx, admin.sealer, mailer, template, &vars, &env, now_ms)? {
            Queued::Queued(q) => (q.id, q.created),
            Queued::Held { id, .. } => (id, true),
        }
    } else {
        let (Some(subject), Some(text)) = (field(b, "subject", SHORT), field(b, "text", TEXT))
        else {
            return Ok(Reply::bad("subject_and_text_required"));
        };
        if subject.chars().any(char::is_control) {
            return Ok(Reply::bad("bad_subject"));
        }
        let m = Message {
            idem_key: key.clone(),
            stream: Stream::Transactional,
            to: to.into(),
            from: admin.from.clone(),
            subject: subject.into(),
            text: text.into(),
            html: None,
            headers: Vec::new(),
            unsub: None,
        };
        let q = enqueue(ctx, admin.sealer, &m, now_ms)?;
        (q.id, q.created)
    };
    let rows: Vec<(String, Option<String>)> = ctx.all(
        "SELECT status, last_error FROM mail_outbox WHERE id = ?1",
        &[&id],
    )?;
    let (status, reason) = rows.into_iter().next().unwrap_or_default();
    Ok(Reply::ok(json!({
        "id": id, "created": created, "status": status, "reason": reason,
    })))
}
