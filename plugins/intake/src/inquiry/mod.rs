//! Contact form (DS-20): `POST /contact` takes a no-JS form post or JSON, runs the host's
//! bot check and rate limit, keeps every submission as an inquiry (`source` =
//! `site:contact`; spam kept, never dropped) and hands the real ones to the host's
//! [`crate::Host::deliver`], which threads them into a mailbox (the block's, else the
//! catch-all) with the visitor as sender, so a reply goes back to them. This plugin
//! sends nothing itself.

mod deliver;
mod web;

pub use deliver::{Contact, CONTACT_KEYS, MAX_FIELD, MAX_MESSAGE};
pub use web::MAX_CONTACT_BODY;

pub(crate) use web::router;
