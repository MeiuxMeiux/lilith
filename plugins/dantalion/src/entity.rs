//! Entities (W7-02): a name and the search terms that find its items. Terms go through
//! lilith-search's [`Expr`] (quoted, ANDed), never raw into `MATCH`.

use lilith_search::Expr;
use lilith_store::params;
use serde::Serialize;

use crate::{Archive, Error, ItemRow, Result};

/// Most items one entity page, pass or report reads.
pub const MAX_ITEMS: i64 = 5_000;

/// One entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entity {
    pub name: String,
    pub terms: String,
}

/// Lower-case letters, digits, `-` and `_`, 1..=40 characters.
pub fn valid_name(s: &str) -> bool {
    (1..=40).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// The entity list over the archive's handle.
#[derive(Debug, Clone)]
pub struct Entities(pub Archive);

impl Entities {
    /// Add or retarget `name`; terms must leave something searchable.
    pub fn put(&self, name: &str, terms: &str) -> Result<Entity> {
        if !valid_name(name) {
            return Err(Error::Invalid("entity name: a-z 0-9 - _ (1-40)".into()));
        }
        if Expr::parse(terms).is_none() {
            return Err(Error::Invalid("no search terms".into()));
        }
        let terms: String = terms.trim().chars().take(200).collect();
        let q = "INSERT INTO dantalion_entities (name, terms, added_at, updated_at)
                 VALUES (?1, ?2, ?3, ?3) ON CONFLICT (name) DO UPDATE SET
                 terms = excluded.terms, updated_at = excluded.updated_at";
        let p = params![name, terms, self.0.now()];
        self.0.store.write(|c| c.execute(q, p).map(|_| ()))?;
        Ok(Entity {
            name: name.into(),
            terms,
        })
    }

    pub fn get(&self, name: &str) -> Result<Option<Entity>> {
        let q = "SELECT name, terms FROM dantalion_entities WHERE name = ?1";
        let r: Option<(String, String)> = self.0.store.read(|c| c.opt(q, [name]))?;
        Ok(r.map(|(name, terms)| Entity { name, terms }))
    }

    pub fn list(&self) -> Result<Vec<Entity>> {
        let q = "SELECT name, terms FROM dantalion_entities ORDER BY name";
        let r: Vec<(String, String)> = self.0.store.read(|c| c.all(q, ()))?;
        Ok(r.into_iter()
            .map(|(name, terms)| Entity { name, terms })
            .collect())
    }

    /// The items an entity's terms find, optionally in one community.
    pub fn items(&self, e: &Entity, community: Option<&str>) -> Result<Vec<ItemRow>> {
        let Some(expr) = Expr::parse(&e.terms) else {
            return Ok(vec![]);
        };
        self.0.search(&expr, community, MAX_ITEMS)
    }
}
