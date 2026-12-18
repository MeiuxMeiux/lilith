//! SEC-T11: what a public filing hands the host for its audit rows. Ids, the number
//! and the reporter kind only: never the title, body, page_url or a file name.

use lilith_store::AuditEvent;
use serde_json::{json, Value};

use crate::row::{Attachment, Ticket};
use crate::Reporter;

/// The one event a filing stages (expanded by [`chain_rows`]).
pub const FILE: &str = "tickets.file";

/// One public event: `tickets.create` once, then `tickets.attach` per screenshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filed<'a> {
    /// `tickets.create` or `tickets.attach`.
    pub action: &'static str,
    /// The ticket id (the audit target).
    pub ticket: &'a str,
    /// The per-product ticket number.
    pub number: i64,
    /// The member id, or `anon` (the anonymous token hash never leaves the book).
    pub reporter: &'a str,
    /// The attachment id for `tickets.attach`.
    pub attachment: Option<&'a str>,
}

/// The events for a filed ticket and its rows, in order.
pub fn events<'a>(t: &'a Ticket, rows: &'a [Attachment]) -> Vec<Filed<'a>> {
    let reporter = match &t.reporter {
        Reporter::User(u) => u.as_str(),
        Reporter::Anon(_) => "anon",
    };
    let one = |action, attachment| Filed {
        action,
        ticket: &t.id,
        number: t.number,
        reporter,
        attachment,
    };
    let mut out = vec![one("tickets.create", None)];
    out.extend(
        rows.iter()
            .map(|a| one("tickets.attach", Some(a.id.as_str()))),
    );
    out
}

/// What a filing stages on the walled store handle (SECURITY-REVIEW-1 P9): one
/// `tickets.file` event carrying the number, reporter kind and attachment ids. The host
/// sink turns it back into the [`events`] chain rows with [`chain_rows`].
pub fn filing(t: &Ticket, rows: &[Attachment]) -> AuditEvent {
    let ev = events(t, rows);
    let ids: Vec<&str> = ev.iter().filter_map(|e| e.attachment).collect();
    let data = json!({ "number": t.number, "reporter": ev[0].reporter, "attachments": ids });
    AuditEvent {
        actor: ev[0].reporter.into(),
        action: FILE.into(),
        target: t.id.clone(),
        data: data.to_string(),
    }
}

/// The chain rows for a staged event: a [`filing`] becomes `tickets.create` then one
/// `tickets.attach` per attachment (data: number, reporter, attachment); any other event
/// passes through as is.
pub fn chain_rows(ev: &AuditEvent) -> Vec<AuditEvent> {
    let parsed: Option<Value> = serde_json::from_str(&ev.data).ok();
    let (true, Some(d)) = (ev.action == FILE, parsed) else {
        return vec![ev.clone()];
    };
    let row = |action: &str, attachment: Option<&Value>| {
        let mut data = json!({ "number": d["number"], "reporter": d["reporter"] });
        if let Some(a) = attachment {
            data["attachment"] = a.clone();
        }
        AuditEvent {
            actor: ev.actor.clone(),
            action: action.into(),
            target: ev.target.clone(),
            data: data.to_string(),
        }
    };
    let mut out = vec![row("tickets.create", None)];
    let ids = d["attachments"].as_array().cloned().unwrap_or_default();
    out.extend(ids.iter().map(|a| row("tickets.attach", Some(a))));
    out
}
