//! BETA-SEC-T4b: the tickets half of the held inbox. A no-JS report (no PoW solution)
//! is held as its urlencoded text fields ([`super::hold`]; shots are never held). A
//! moderator's release files it once through `Book::create` as an anonymous reporter,
//! plus one `tickets.create` audit row (`{number, reporter: "anon", via: "held"}`, no
//! user text). While the plugin is disabled a release files nothing (disabled = inert).

use std::sync::Arc;

use lilith_kernel::plugins::state::enabled;
use lilith_plugin_tickets::{Kind, NewTicket, Reporter};
use lilith_store::{Store, Ulid};

use crate::wire::anansi_held::Release;

/// The ticket these text fields file (fresh anonymous reporter); `None` when the kind or
/// title is missing or blank (such a post is refused, never held).
pub fn ticket(fields: &[(String, String)]) -> Option<NewTicket> {
    let get = |k: &str| fields.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    Some(NewTicket {
        title: get("title").filter(|t| !t.trim().is_empty())?.to_owned(),
        body: get("body").unwrap_or("").to_owned(),
        kind: Kind::parse(get("kind")?)?,
        page_url: get("page_url").filter(|u| !u.is_empty()).map(str::to_owned),
        user_agent: String::new(),
        reporter: Reporter::anonymous(&Ulid::new().to_string()),
    })
}

/// `next`, with released tickets reports filed here (every other route passes through).
pub fn wrap(next: Release, store: &Store) -> Release {
    let store = store.clone();
    Arc::new(move |route, body, origin| {
        if route == super::NEW {
            file(&store, body, origin)
        } else {
            next(route, body, origin)
        }
    })
}

fn file(store: &Store, body: &[u8], origin: &str) -> Result<(), String> {
    if !enabled(store, super::super::ID).map_err(|e| e.to_string())? {
        return Err("tickets disabled".into());
    }
    let fields: Vec<(String, String)> = form_urlencoded::parse(body).into_owned().collect();
    let new = ticket(&fields).ok_or("held report does not file")?;
    let book = crate::wire::tickets_gate::tickets::book(store, origin)?;
    let t = book.create(&new).map_err(|e| e.to_string())?;
    let data = serde_json::json!({ "number": t.number, "reporter": "anon", "via": "held" });
    let data = data.to_string();
    store
        .write(|c| crate::audit::append_on(c, "anon", "tickets.create", &t.id, &data))
        .map_err(|e| e.to_string())
}
