//! Pricing (W5-01b): wraps lilith-pricing (W5-01a). [`books`] stores the price book as
//! insert-only revisions in `pricing_books` (the live book is the latest row that still
//! decodes); [`public`] serves `GET /book` and the rate-limited `POST /quote`; [`admin`]
//! serves the book editor and its history behind `pricing.edit`. Routes mount under
//! `/p/pricing` through the kernel gate: disabled = 404, rows kept, disable never deletes.

pub mod admin;
pub mod books;
pub mod doc;
pub mod host;
pub mod public;

use std::fmt;
use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

pub use books::{Books, Live, PutError, Revision};
pub use doc::{Doc, COUPON_INVALID};
pub use host::{Caller, Host, EDIT_PERM};

/// The plugin. `Default` has nothing wired (manifest and contract checks only).
#[derive(Default, Clone)]
pub struct Pricing {
    wired: Option<(Books, Arc<dyn Host>)>,
}

impl Pricing {
    /// The plugin over the host's revision store and services; every route mounts.
    pub fn new(books: Books, host: Arc<dyn Host>) -> Self {
        Self {
            wired: Some((books, host)),
        }
    }
}

impl fmt::Debug for Pricing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pricing").finish_non_exhaustive()
    }
}

impl Plugin for Pricing {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: include_str!("../migrations/0001_init.sql"),
        }]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "pricing ok" }));
        Some(match &self.wired {
            Some((books, host)) => {
                let st = public::St {
                    books: books.clone(),
                    host: host.clone(),
                };
                r.merge(public::router(st.clone())).merge(admin::router(st))
            }
            None => r,
        })
    }
}
