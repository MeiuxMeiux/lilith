//! The clients registry form (Y16-01): what the owner sends to create or edit a client,
//! and the checks every field passes before a revision row is written.

use serde::Deserialize;

use crate::key::HumanKey;
use crate::Error;

/// Update channels a client may follow (the releases plugin's names).
pub const CHANNELS: &[&str] = &["stable", "beta"];
const MAX_NAME: usize = 80;
const MAX_SLUG: usize = 48;

/// What the owner fills in to create or edit a client (an edit sends the whole form).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewClient {
    pub name: String,
    pub plan: String,
    #[serde(default)]
    pub skin: String,
    #[serde(default)]
    pub brand: String,
    #[serde(default)]
    pub keys_slot: String,
    #[serde(default = "stable")]
    pub channel: String,
    /// A licence key's public id (`key_id`), or empty for none.
    #[serde(default)]
    pub licence: String,
}

fn stable() -> String {
    "stable".into()
}

/// A clean form: every field checked, the licence resolved later against the keys table.
pub(crate) struct Clean(pub(crate) [String; 7]);

fn plain(s: &str, max: usize, why: &'static str) -> Result<String, Error> {
    let s = s.trim();
    if s.len() > max || s.chars().any(char::is_control) || HumanKey::parse(s).is_ok() {
        return Err(Error::Invalid(why));
    }
    Ok(s.to_string())
}

/// Lowercase letters, digits, '-', '_' and '.', or empty.
fn slug(s: &str, why: &'static str) -> Result<String, Error> {
    let s = s.trim();
    let ok = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_.".contains(c);
    if s.len() > MAX_SLUG || !s.chars().all(ok) {
        return Err(Error::Invalid(why));
    }
    Ok(s.to_string())
}

pub(crate) fn clean(n: &NewClient) -> Result<Clean, Error> {
    let name = plain(&n.name, MAX_NAME, "name is 1 to 80 characters")?;
    if name.is_empty() {
        return Err(Error::Invalid("name is 1 to 80 characters"));
    }
    let plan = slug(&n.plan, "plan is a short lowercase id")?;
    if plan.is_empty() {
        return Err(Error::Invalid("plan is a short lowercase id"));
    }
    let channel = n.channel.trim().to_string();
    if !CHANNELS.contains(&channel.as_str()) {
        return Err(Error::Invalid("channel is stable or beta"));
    }
    Ok(Clean([
        name,
        plan,
        slug(&n.skin, "skin is a skin id")?,
        slug(&n.brand, "brand is a brand pack id")?,
        slug(&n.keys_slot, "keys slot is a vault slot name, not a key")?,
        channel,
        slug(&n.licence.to_ascii_lowercase(), "licence is a key id")?,
    ]))
}
