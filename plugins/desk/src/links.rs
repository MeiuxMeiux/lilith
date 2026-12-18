//! Draft links: a reviewer shares a read-only draft with someone outside the desk. The
//! token is 32 random bytes (hex), shown once; only its SHA-256 is stored. Rotate kills
//! the old token and mints a new one; revoke kills it; every link expires. Rows stay.

use lilith_store::{params, Conn, Ulid};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::desk::{story_in, Desk};
use crate::error::{Error, Result};
use crate::model::{Story, REVIEW};

/// Default and longest link life.
pub const LINK_MS: i64 = 7 * 24 * 60 * 60 * 1000;
pub const MAX_LINK_MS: i64 = 30 * 24 * 60 * 60 * 1000;

/// A link as stored (never the token).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Link {
    pub id: String,
    pub story_id: String,
    pub expires_at: i64,
}

/// A freshly minted link and its token (the only time the token is seen).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Minted {
    pub link: Link,
    pub token: String,
}

/// SHA-256 of the token, hex.
pub fn hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn token() -> Result<String> {
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(|e| Error::Bad(format!("random: {e}")))?;
    Ok(raw.iter().map(|b| format!("{b:02x}")).collect())
}

fn live_link(c: &Conn<'_>, id: &str, now: i64) -> Result<(String, i64)> {
    let q = "SELECT story_id, expires_at FROM desk_links
             WHERE id = ?1 AND revoked_at IS NULL AND expires_at > ?2";
    c.opt::<(String, i64)>(q, params![id, now])?
        .ok_or(Error::DeadLink)
}

impl Desk {
    fn insert_link(&self, c: &Conn<'_>, story: &str, actor: &str, ttl: i64) -> Result<Minted> {
        let (id, tok, now) = (Ulid::new().to_string(), token()?, self.now());
        let expires_at = now + ttl;
        c.execute(
            "INSERT INTO desk_links (id, story_id, token_hash, created_by, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, story, hash(&tok), actor, now, expires_at],
        )?;
        let link = Link {
            id,
            story_id: story.into(),
            expires_at,
        };
        Ok(Minted { link, token: tok })
    }

    fn log_link(
        &self,
        c: &crate::tx::Tx<'_, '_>,
        story: &str,
        act: &str,
        actor: &str,
        link: &str,
    ) -> Result<()> {
        let st = story_in(c, story)?.state;
        self.note(c, story, st.as_str(), act, actor, link)
    }

    /// Mint a draft link for `story` living `ttl_ms` (`None` = [`LINK_MS`], capped at
    /// [`MAX_LINK_MS`]) (`desk.review`).
    pub fn mint_link(&self, actor: &str, story: &str, ttl_ms: Option<i64>) -> Result<Minted> {
        self.need(actor, REVIEW)?;
        let ttl = ttl_ms.unwrap_or(LINK_MS);
        if !(1..=MAX_LINK_MS).contains(&ttl) {
            return Err(Error::Bad(format!(
                "link life must be 1..={MAX_LINK_MS} ms"
            )));
        }
        self.write(|c| {
            story_in(c, story)?;
            let m = self.insert_link(c, story, actor, ttl)?;
            self.log_link(c, story, "link.mint", actor, &m.link.id)?;
            Ok(m)
        })
    }

    /// Kill link `id` and mint its replacement with the same remaining life.
    pub fn rotate_link(&self, actor: &str, id: &str) -> Result<Minted> {
        self.need(actor, REVIEW)?;
        let now = self.now();
        self.write(|c| {
            let (story, expires_at) = live_link(c, id, now)?;
            c.execute(
                "UPDATE desk_links SET revoked_at = ?2 WHERE id = ?1",
                params![id, now],
            )?;
            let m = self.insert_link(c, &story, actor, expires_at - now)?;
            self.log_link(c, &story, "link.rotate", actor, &m.link.id)?;
            Ok(m)
        })
    }

    /// Kill link `id` (its row stays with `revoked_at`).
    pub fn revoke_link(&self, actor: &str, id: &str) -> Result<()> {
        self.need(actor, REVIEW)?;
        let now = self.now();
        self.write(|c| {
            let (story, _) = live_link(c, id, now)?;
            c.execute(
                "UPDATE desk_links SET revoked_at = ?2 WHERE id = ?1",
                params![id, now],
            )?;
            self.log_link(c, &story, "link.revoke", actor, id)
        })
    }

    /// The story behind a live draft-link token (no session needed).
    pub fn open_link(&self, token: &str) -> Result<Story> {
        if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::DeadLink);
        }
        let now = self.now();
        let q = "SELECT story_id FROM desk_links
                 WHERE token_hash = ?1 AND revoked_at IS NULL AND expires_at > ?2";
        self.store.read(|c| {
            Ok(match c.opt::<(String,)>(q, params![hash(token), now])? {
                Some((id,)) => story_in(c, &id),
                None => Err(Error::DeadLink),
            })
        })?
    }
}
