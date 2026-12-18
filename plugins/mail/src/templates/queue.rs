//! Render then enqueue. A render refusal (missing required variable, bad link,
//! unknown template) never sends: the outbox row is inserted `held` with the reason,
//! so a human sees it. Held rows are never retried automatically.

use std::collections::BTreeMap;

use lilith_sdk::caps::{CapError, Ctx};

use super::{Mailer, Theme};
use crate::lists::Sealer;
use crate::send::outbox::insert;
use crate::send::{enqueue, Enqueued, Message, Status, Stream};

/// Who and how: everything about a message except its rendered content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    pub idem_key: String,
    pub stream: Stream,
    pub to: String,
    pub from: String,
    pub theme: Theme,
}

/// Outcome: queued for the drain, or held with the refusal reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Queued {
    Queued(Enqueued),
    Held { id: i64, reason: String },
}

/// Render `template` with `vars` and queue it, or hold the row with the reason.
pub fn queue<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    mailer: &Mailer,
    template: &str,
    vars: &BTreeMap<String, String>,
    env: &Envelope,
    now_ms: i64,
) -> Result<Queued, CapError> {
    let r = mailer.render(template, vars, env.theme);
    let mut m = Message {
        idem_key: env.idem_key.clone(),
        stream: env.stream,
        to: env.to.clone(),
        from: env.from.clone(),
        subject: format!("(held) template {template}"),
        text: String::new(),
        html: None,
        headers: Vec::new(),
        unsub: None,
    };
    match r {
        Ok(r) => {
            (m.subject, m.text, m.html) = (r.subject, r.text, Some(r.html));
            enqueue(ctx, s, &m, now_ms).map(Queued::Queued)
        }
        Err(e) => {
            let reason = e.to_string();
            let q = insert(ctx, s, &m, (Status::Held, Some(&reason)), now_ms)?;
            Ok(Queued::Held { id: q.id, reason })
        }
    }
}
