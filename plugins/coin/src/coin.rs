//! One coin: its stored shape, the public view, the settings rule, and the row reader.
//! The token field is a vault NAME only (never a value); the public view leaves it out.

use lilith_store::FromRow;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{dest, Error, Result, TOKEN};

/// One coin as stored and edited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coin {
    pub slug: String,
    pub label: String,
    /// Provider base URL (`https://<host>[/<path>]`); the short link is `<base>/<key_slug>`.
    pub provider: String,
    pub key_id: i64,
    pub key_slug: String,
    /// Vault name of the provider token; `None` = show-only.
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub front: Option<String>,
    #[serde(default)]
    pub back: Option<String>,
    pub destination: String,
    /// DS-95: shown on the site; hidden keeps the row (public show = 404, no face).
    #[serde(default = "yes")]
    pub shown: bool,
}

fn yes() -> bool {
    true
}

impl Coin {
    /// The public short link printed on the coin.
    pub fn link(&self) -> String {
        format!("{}/{}", self.provider.trim_end_matches('/'), self.key_slug)
    }

    /// What anyone may see: no provider id, no token name.
    pub fn public(&self) -> Value {
        json!({
            "slug": self.slug, "label": self.label, "link": self.link(),
            "front": self.front, "back": self.back, "destination": self.destination,
        })
    }

    /// The admin view: the public one plus the settings the panel saves back (the token
    /// as its vault NAME, never a value) and `shown`.
    pub fn admin(&self) -> Value {
        let mut v = self.public();
        for (k, x) in [
            ("provider", json!(self.provider)),
            ("key_id", json!(self.key_id)),
        ] {
            v[k] = x;
        }
        v["key_slug"] = json!(self.key_slug);
        v["token"] = json!(self.token);
        v["shown"] = json!(self.shown);
        v
    }

    pub(crate) fn valid(&self) -> Result<()> {
        let slug = |s: &str| {
            !s.is_empty()
                && s.len() <= 64
                && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        };
        if !slug(&self.slug) || !slug(&self.key_slug) {
            return Err(Error::Bad("slug"));
        }
        if self.label.trim().is_empty() || self.label.len() > 120 || self.key_id <= 0 {
            return Err(Error::Bad("label or key id"));
        }
        if self.token.as_deref().is_some_and(|t| t != TOKEN) {
            return Err(Error::Bad("token must be the declared vault name"));
        }
        let face = |f: &Option<String>| f.as_deref().is_none_or(|p| p.starts_with("/p/media/"));
        if !face(&self.front) || !face(&self.back) {
            return Err(Error::Bad("faces are media library paths"));
        }
        dest::check(&self.provider)?;
        dest::check(&self.destination).map(drop)
    }
}

pub(crate) const COLS: &str =
    "slug, label, provider, key_id, key_slug, token, front, back, destination, shown";

impl FromRow for Coin {
    fn from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Coin {
            slug: r.get(0)?,
            label: r.get(1)?,
            provider: r.get(2)?,
            key_id: r.get(3)?,
            key_slug: r.get(4)?,
            token: r.get(5)?,
            front: r.get(6)?,
            back: r.get(7)?,
            destination: r.get(8)?,
            shown: r.get(9)?,
        })
    }
}
