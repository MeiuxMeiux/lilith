//! `pricing_books`: insert-only revisions. [`Books::put`] validates before it writes
//! (a bad document never becomes a row), then appends version `max + 1` and the audit
//! event in one transaction. Rows are never updated or deleted (triggers enforce it).
//! The store is a handle walled to `pricing_` (SECURITY-REVIEW-1 P9); the audit event
//! commits through the handle's host sink, same transaction.

use lilith_pricing::PricingError;
use lilith_store::{AuditEvent, PluginStore, Ulid};
use serde::Serialize;

use crate::doc::Doc;

/// The live book: its revision number and the decoded document.
#[derive(Debug, Clone)]
pub struct Live {
    pub version: i64,
    pub doc: Doc,
}

/// One revision's metadata (history lists never carry the document).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Revision {
    pub id: String,
    pub version: i64,
    pub author: String,
    pub created_at: i64,
}

/// Why a put failed.
#[derive(Debug)]
pub enum PutError {
    /// The document did not decode or validate (no row written).
    Invalid(PricingError),
    Store(lilith_store::Error),
}

/// The revision store over a host-built, walled store handle.
#[derive(Clone)]
pub struct Books {
    store: PluginStore,
}

impl std::fmt::Debug for Books {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Books").finish_non_exhaustive()
    }
}

impl Books {
    /// Books over `store`, walled by the host to `pricing_` (with its audit sink for puts).
    pub fn new(store: PluginStore) -> Self {
        Self { store }
    }

    /// The latest row that still decodes (`None` before the first put).
    pub fn live(&self) -> lilith_store::Result<Option<Live>> {
        let q = "SELECT version, json FROM pricing_books ORDER BY version DESC";
        let rows: Vec<(i64, String)> = self.store.read(|c| c.all(q, []))?;
        Ok(rows.into_iter().find_map(|(version, json)| {
            Doc::from_json(&json).ok().map(|doc| Live { version, doc })
        }))
    }

    /// Validate `json`, then append it as the next revision by `author` at `now_ms`.
    pub fn put(&self, json: &str, author: &str, now_ms: i64) -> Result<Revision, PutError> {
        let doc = Doc::from_json(json).map_err(PutError::Invalid)?;
        let text = serde_json::to_string(&doc).map_err(|e| {
            PutError::Invalid(PricingError::new(
                lilith_pricing::codes::DECODE,
                e.to_string(),
            ))
        })?;
        let id = Ulid::new().to_string();
        self.store
            .write_audited(|c| {
                let q = "SELECT COALESCE(MAX(version), 0) + 1 FROM pricing_books";
                let (version,): (i64,) = c.one(q, [])?;
                let ev = AuditEvent {
                    actor: author.to_string(),
                    action: "pricing.book.put".into(),
                    target: id.clone(),
                    data: format!("{{\"version\":{version}}}"),
                };
                c.execute(
                    "INSERT INTO pricing_books (id, version, json, author, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    (&id, version, &text, author, now_ms),
                )?;
                let rev = Revision {
                    id: id.clone(),
                    version,
                    author: author.to_string(),
                    created_at: now_ms,
                };
                Ok((rev, Some(ev)))
            })
            .map_err(PutError::Store)
    }

    /// Every revision, newest first (metadata only).
    pub fn revisions(&self) -> lilith_store::Result<Vec<Revision>> {
        let q = "SELECT id, version, author, created_at FROM pricing_books ORDER BY version DESC";
        let rows: Vec<(String, i64, String, i64)> = self.store.read(|c| c.all(q, []))?;
        Ok(rows
            .into_iter()
            .map(|(id, version, author, created_at)| Revision {
                id,
                version,
                author,
                created_at,
            })
            .collect())
    }
}
