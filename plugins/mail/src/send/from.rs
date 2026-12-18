//! Send-as: From is a per-address setting. A held address (`mail_addresses`, active) sends
//! as `"Display" <local@domain>` on the product domain (`boxes.domain`); system mail uses
//! the address named by the `from.system` setting, else the configured fallback.
//! Replies and compose (with signature) live in [`super::answer`].

use lilith_sdk::caps::{CapError, Ctx};

use crate::boxes::DOMAIN_KEY;

/// Settings key: local part of the address system mail is sent from (e.g. `bookings`).
pub const SYSTEM_KEY: &str = "from.system";

/// Longest `References` value sent (the oldest ids are dropped first).
const REFS_CAP: usize = 1900;

/// One sending identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sender {
    pub address_id: i64,
    /// Bare `local@domain`, lowercased.
    pub email: String,
    pub display: String,
    pub signature: String,
}

impl Sender {
    /// The From header value: `"Display" <local@domain>` (bare address without a name).
    pub fn header(&self) -> String {
        named(&self.display, &self.email)
    }
}

/// `"name" <email>` with quotes, backslashes and control characters dropped from the name.
pub fn named(name: &str, email: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| !c.is_control() && !"\"\\<>".contains(*c))
        .collect();
    let clean = clean.trim();
    if clean.is_empty() {
        email.to_string()
    } else {
        format!("\"{clean}\" <{email}>")
    }
}

fn setting<H>(ctx: &Ctx<'_, H>, key: &str) -> Result<Option<String>, CapError> {
    let rows: Vec<(String,)> =
        ctx.all("SELECT value FROM mail_settings WHERE key = ?1", &[&key])?;
    Ok(rows
        .into_iter()
        .next()
        .map(|r| r.0.trim().to_ascii_lowercase())
        .filter(|v| !v.is_empty()))
}

/// The product domain, lowercased; None until configured.
pub fn domain<H>(ctx: &Ctx<'_, H>) -> Result<Option<String>, CapError> {
    setting(ctx, DOMAIN_KEY)
}

/// The identity of an active address; None when unknown, inactive or no domain is set.
pub fn of<H>(ctx: &Ctx<'_, H>, address_id: i64) -> Result<Option<Sender>, CapError> {
    let Some(d) = domain(ctx)? else {
        return Ok(None);
    };
    let rows: Vec<(String, String, String)> = ctx.all(
        "SELECT local_part, display_name, signature FROM mail_addresses
         WHERE id = ?1 AND active = 1",
        &[&address_id],
    )?;
    Ok(rows
        .into_iter()
        .next()
        .map(|(l, display, signature)| Sender {
            address_id,
            email: format!("{}@{d}", l.to_ascii_lowercase()),
            display,
            signature,
        }))
}

/// The address id of an active local part.
pub fn by_local<H>(ctx: &Ctx<'_, H>, local: &str) -> Result<Option<i64>, CapError> {
    let rows: Vec<(i64,)> = ctx.all(
        "SELECT id FROM mail_addresses WHERE local_part = ?1 AND active = 1",
        &[&local.trim().to_ascii_lowercase()],
    )?;
    Ok(rows.first().map(|r| r.0))
}

/// From for system mail (booking confirmations, auto-replies): the `from.system`
/// address when it is set and active, else `fallback` (the configured From).
pub fn system<H>(ctx: &Ctx<'_, H>, fallback: &str) -> Result<String, CapError> {
    let Some(local) = setting(ctx, SYSTEM_KEY)? else {
        return Ok(fallback.to_string());
    };
    Ok(match by_local(ctx, &local)? {
        Some(id) => of(ctx, id)?.map_or(fallback.to_string(), |s| s.header()),
        None => fallback.to_string(),
    })
}

/// Point system mail at an existing active local part (`None` clears it).
pub fn set_system<H>(ctx: &Ctx<'_, H>, local: Option<&str>, now_ms: i64) -> Result<bool, CapError> {
    let value = match local {
        Some(l) if by_local(ctx, l)?.is_some() => l.trim().to_ascii_lowercase(),
        Some(_) => return Ok(false),
        None => String::new(),
    };
    ctx.execute(
        "INSERT INTO mail_settings (key, value, updated_ms) VALUES (?1, ?2, ?3)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_ms = excluded.updated_ms",
        &[&SYSTEM_KEY, &value, &now_ms],
    )?;
    Ok(true)
}

/// The text plus the address signature (after the `-- ` separator).
pub fn body(text: &str, s: &Sender) -> String {
    match s.signature.trim() {
        "" => text.to_string(),
        sig => format!("{text}\n\n-- \n{sig}"),
    }
}

/// `References` for a reply: the parent's refs plus its Message-ID, newest kept.
pub fn references(refs: &str, parent: &str) -> String {
    let mut ids: Vec<&str> = refs.split_whitespace().collect();
    if !parent.is_empty() && !ids.contains(&parent) {
        ids.push(parent);
    }
    while ids.iter().map(|i| i.len() + 1).sum::<usize>() > REFS_CAP {
        ids.remove(0);
    }
    ids.join(" ")
}

/// `Re: subject` unless it already starts with `Re:`.
pub fn re(subject: &str) -> String {
    let lower = subject.trim_start().to_ascii_lowercase();
    if lower.starts_with("re:") {
        subject.to_string()
    } else {
        format!("Re: {subject}")
    }
}
