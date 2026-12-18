//! DS-20 contact delivery: a checked contact submission becomes the first message of a
//! mailbox thread through mail's scoped ctx and its own inbound path
//! ([`lilith_plugin_mail::boxes::receive`]): routed to the block's address on the product
//! domain, else the catch-all; the visitor is the sender (so a reply answers them).
//! Idempotent on the inquiry id. Nothing is sent here; a `forward` address only marks the
//! message for mail's forwarding job, which obeys test mode. Mail off = Err (the inquiry stays).

use lilith_plugin_intake::Contact;
use serde_json::{json, Value};

/// The synthetic inbound payload (Postmark's shape) for one submission.
pub fn payload(c: &Contact, domain: Option<&str>) -> Value {
    let to: Vec<Value> = c
        .mailbox
        .iter()
        .map(|b| json!({ "Email": format!("{b}@{}", domain.unwrap_or("localhost")) }))
        .collect();
    let id = format!("form-{}", c.inquiry);
    json!({
        "MessageID": id,
        "From": c.email,
        "FromFull": { "Email": c.email, "Name": c.name },
        "FromName": c.name,
        "To": to.first().and_then(|t| t["Email"].as_str()).unwrap_or(""),
        "ToFull": to,
        "Subject": c.subject_line(),
        "Headers": [{ "Name": "Message-ID", "Value": format!("<{id}@contact.invalid>") }],
        "SpamScore": if c.flagged { Some(5.0) } else { None },
    })
}

/// Thread `c` into its mailbox; `Err` when mail is off or no address takes it.
#[cfg(feature = "mail")]
pub fn deliver(w: &crate::wire::Wiring, c: &Contact, now_ms: i64) -> Result<(), String> {
    use lilith_plugin_mail::boxes::{receive, Routed};
    let (plugins, host) = w.get()?;
    let scoped = plugins
        .scoped(crate::wire::mail::ID, host)
        .map_err(|e| format!("mail off: {e}"))?;
    let ctx = scoped.ctx();
    let e = |e: lilith_sdk::caps::CapError| e.to_string();
    let domain = lilith_plugin_mail::send::from::domain(&ctx).map_err(e)?;
    let v = payload(c, domain.as_deref());
    match receive(&ctx, &v, None, (&c.text(), ""), now_ms).map_err(e)? {
        Routed::Stored { .. } => Ok(()),
        Routed::Unrouted => Err("no mailbox and no catch-all".into()),
    }
}

#[cfg(not(feature = "mail"))]
pub fn deliver(_: &crate::wire::Wiring, _: &Contact, _: i64) -> Result<(), String> {
    Err("mail not compiled in".into())
}
