//! Per-section settings in `community_node_settings`, nearest ancestor wins (NULL =
//! inherit; nothing set anywhere = off). `votes`: off | up | updown. `reactions`: a
//! comma list of shortcodes, each from [`ALLOWED`]; empty = off. Upserts only.

use lilith_store::{params, Conn};

use super::Votes;
use crate::comments::{Error, Result};

const VOTES: &str = "votes";
const REACTIONS: &str = "reactions";

/// Every shortcode a section may enable (no free text, no custom emoji).
pub const ALLOWED: [&str; 8] = [
    "thumbsup", "heart", "laugh", "hooray", "confused", "eyes", "rocket", "thinking",
];

/// How votes work in a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    /// Upvotes only.
    Up,
    /// Upvotes and downvotes.
    UpDown,
}

impl Mode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Up => "up",
            Self::UpDown => "updown",
        }
    }
    fn parse(s: &str) -> Self {
        match s {
            "up" => Self::Up,
            "updown" => Self::UpDown,
            _ => Self::Off,
        }
    }
}

/// The nearest explicit value of `key` on the lineage (node first).
fn inherited(c: &Conn<'_>, lineage: &[String], key: &str) -> Result<Option<String>> {
    for n in lineage {
        let v: Option<(Option<String>,)> = c.opt(
            "SELECT value FROM community_node_settings WHERE node_id = ?1 AND key = ?2",
            params![n, key],
        )?;
        if let Some((Some(v),)) = v {
            return Ok(Some(v));
        }
    }
    Ok(None)
}

pub(super) fn mode_in(c: &Conn<'_>, lineage: &[String]) -> Result<Mode> {
    Ok(inherited(c, lineage, VOTES)?.map_or(Mode::Off, |v| Mode::parse(&v)))
}

pub(super) fn reactions_in(c: &Conn<'_>, lineage: &[String]) -> Result<Vec<String>> {
    Ok(inherited(c, lineage, REACTIONS)?
        .map(|v| {
            v.split(',')
                .filter(|s| ALLOWED.contains(s))
                .map(String::from)
                .collect()
        })
        .unwrap_or_default())
}

impl Votes {
    /// The effective vote mode at `node`.
    pub fn vote_mode(&self, node: &str) -> Result<Mode> {
        let l = self.comments.lineage(node)?;
        self.comments.read(|c| mode_in(c, &l))
    }

    /// Set the vote mode at `node` for its subtree (admin; host checks the permission).
    pub fn set_vote_mode(&self, node: &str, m: Mode) -> Result<()> {
        self.put(node, VOTES, Some(m.as_str().into()))
    }

    /// Drop `node`'s own vote mode: inherit from the nearest ancestor again.
    pub fn inherit_vote_mode(&self, node: &str) -> Result<()> {
        self.put(node, VOTES, None)
    }

    /// The reaction shortcodes enabled at `node` (empty = reactions off).
    pub fn reactions_allowed(&self, node: &str) -> Result<Vec<String>> {
        let l = self.comments.lineage(node)?;
        self.comments.read(|c| reactions_in(c, &l))
    }

    /// Enable exactly `codes` at `node` (each from [`ALLOWED`]; empty = off here).
    pub fn set_reactions(&self, node: &str, codes: &[&str]) -> Result<()> {
        if codes.iter().any(|c| !ALLOWED.contains(c)) {
            return Err(Error::Bad("reaction not in the allowlist"));
        }
        let mut v: Vec<&str> = codes.to_vec();
        v.sort_unstable();
        v.dedup();
        self.put(node, REACTIONS, Some(v.join(",")))
    }

    /// Drop `node`'s own reaction set: inherit again.
    pub fn inherit_reactions(&self, node: &str) -> Result<()> {
        self.put(node, REACTIONS, None)
    }

    fn put(&self, node: &str, key: &str, v: Option<String>) -> Result<()> {
        self.comments.lineage(node)?;
        let now = self.comments.now();
        self.comments.write(|c| {
            c.execute(
                "INSERT INTO community_node_settings (node_id, key, value, updated_at)
                 VALUES (?1, ?2, ?3, ?4) ON CONFLICT (node_id, key)
                 DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                params![node, key, v, now],
            )?;
            Ok(())
        })
    }
}
