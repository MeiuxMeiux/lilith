//! The mail half of the accept relay: one confirmation per accept, inserted `held`
//! through mail's scoped ctx (to the requester, from `no-reply@<mail domain>`). Held
//! means a human reads and releases it; this never sends. Idem key checked first.

use lilith_plugin_intake::request::Request;

use super::Accepts;

/// Mail compiled in and enabled.
#[cfg(feature = "mail")]
pub fn on(a: &Accepts) -> bool {
    a.on(crate::wire::mail::ID)
}

#[cfg(not(feature = "mail"))]
pub fn on(_: &Accepts) -> bool {
    false
}

#[cfg(not(feature = "mail"))]
pub fn confirm(_: &crate::wire::Wiring, _: &Request, _: &str, _: i64) -> Result<bool, String> {
    Ok(false)
}

#[cfg(not(feature = "mail"))]
pub fn hold(
    _: &crate::wire::Wiring,
    _: &str,
    _: (String, String),
    _: (&str, &str),
    _: i64,
) -> Result<bool, String> {
    Ok(false)
}

/// The confirmation's subject and plain text (product-neutral; the owner edits it
/// before release).
pub fn text(r: &Request) -> (String, String) {
    let subject = format!("Confirmed: {}", r.day);
    let place = super::detail(r, "venue");
    let at = if place.is_empty() {
        String::new()
    } else {
        format!(" at {place}")
    };
    let body = format!(
        "Hello {},\n\nYour request for {}{at} is confirmed.\n\nReply to this mail with any \
         questions.\n",
        r.name, r.day
    );
    (subject, body)
}

/// Insert the held confirmation keyed `key`; false when that key is already queued.
#[cfg(feature = "mail")]
pub fn confirm(w: &crate::wire::Wiring, r: &Request, key: &str, now: i64) -> Result<bool, String> {
    let why = "booking confirmation: review, then release";
    hold(w, &r.email, text(r), (key, why), now)
}

/// Insert one held transactional mail to `to` keyed `key` (from `no-reply@<mail
/// domain>`, `why` shown to the human who releases it); false when the key is queued.
#[cfg(feature = "mail")]
pub fn hold(
    w: &crate::wire::Wiring,
    to: &str,
    (subject, text): (String, String),
    (key, why): (&str, &str),
    now: i64,
) -> Result<bool, String> {
    use lilith_plugin_mail::lists::VaultSealer;
    use lilith_plugin_mail::send::outbox::insert;
    use lilith_plugin_mail::send::{Message, Status, Stream};
    let (plugins, host) = w.get()?;
    let scoped = plugins
        .scoped(crate::wire::mail::ID, host)
        .map_err(|e| format!("mail off: {e}"))?;
    let ctx = scoped.ctx();
    let e = |e: lilith_sdk::caps::CapError| e.to_string();
    let seen: Vec<(i64,)> = ctx
        .all("SELECT id FROM mail_outbox WHERE idem_key = ?1", &[&key])
        .map_err(e)?;
    if !seen.is_empty() {
        return Ok(false);
    }
    let sealer = VaultSealer::from_ctx(&ctx).map_err(|e| e.to_string())?;
    let domain = lilith_plugin_mail::send::from::domain(&ctx).map_err(e)?;
    let m = Message {
        idem_key: key.to_string(),
        stream: Stream::Transactional,
        to: to.to_string(),
        from: format!("no-reply@{}", domain.as_deref().unwrap_or("localhost")),
        subject,
        text,
        html: None,
        headers: Vec::new(),
        unsub: None,
    };
    insert(&ctx, &sealer, &m, (Status::Held, Some(why)), now).map_err(e)?;
    Ok(true)
}
