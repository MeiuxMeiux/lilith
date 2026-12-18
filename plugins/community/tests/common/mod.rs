//! Shared test rig: an in-memory store with the community migration applied through
//! the guarded store, a hand-advanced clock, a fake content tree (lineage port), a
//! fixed member set and handle map ("Nocturne" fixtures).
#![allow(dead_code)]

pub mod moderation;
pub mod notify;
pub mod polls;
pub mod votes;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use lilith_plugin_community::comments::Limiter;
use lilith_plugin_community::{Comments, NewComment, Ports};
use lilith_store::Store;
use serde_json::{json, Value};

/// A hand-advanced clock (milliseconds).
#[derive(Debug, Clone)]
pub struct Manual(pub Arc<AtomicI64>);

impl Manual {
    pub fn advance(&self, ms: i64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
    pub fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

pub const ADA: &str = "member-ada";
pub const BO: &str = "member-bo";
/// The proof token the fake bot check accepts.
pub const PROOF: &str = "proof-ok";

/// Nocturne's fake tree: (node, parent).
const TREE: [(&str, Option<&str>); 5] = [
    ("nocturne", None),
    ("docs", Some("nocturne")),
    ("guides", Some("docs")),
    ("setup", Some("guides")),
    ("blog", Some("nocturne")),
];

fn lineage(node: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut cur = Some(node);
    while let Some(n) = cur {
        let (_, parent) = TREE.iter().find(|(id, _)| *id == n)?;
        out.push(n.to_string());
        cur = *parent;
    }
    Some(out)
}

const MIGRATIONS: [&str; 6] = [
    include_str!("../../migrations/0001_init.sql"),
    include_str!("../../migrations/0002_moderation.sql"),
    include_str!("../../migrations/0003_votes.sql"),
    include_str!("../../migrations/0004_polls.sql"),
    include_str!("../../migrations/0005_notify.sql"),
    include_str!("../../migrations/0006_paths.sql"),
];

/// A fresh in-memory store with every community migration applied.
pub fn store(name: &str) -> Store {
    let store = Store::memory(name).unwrap();
    let body: String = MIGRATIONS
        .concat()
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    store
        .write(|c| {
            for stmt in body.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                c.execute(stmt, [])?;
            }
            Ok(())
        })
        .unwrap();
    store
}

/// Fresh comments (unique in-memory db per `name`), roomy rate limit, and the clock.
pub fn rig(name: &str) -> (Comments, Manual) {
    rig_with(name, &[ADA, BO])
}

/// [`rig`] with a chosen member set.
pub fn rig_with(name: &str, members: &[&'static str]) -> (Comments, Manual) {
    rig_on(store(name), members)
}

/// [`rig_with`] over a store the test keeps a handle to.
pub fn rig_on(store: Store, members: &[&'static str]) -> (Comments, Manual) {
    let members = members.to_vec();
    let clock = Manual(Arc::new(AtomicI64::new(1_700_000_000_000)));
    let c = clock.clone();
    let now: lilith_plugin_community::comments::Clock = Arc::new(move || c.now());
    let ports = Ports {
        clock: now.clone(),
        lineage: Arc::new(lineage),
        is_member: Arc::new(move |m: &str| members.contains(&m)),
        // Stand-in for the A2-09 skeleton lookup: case-folded handle.
        resolve: Arc::new(|h: &str| match h.to_ascii_lowercase().as_str() {
            "ada" => Some(ADA.into()),
            "bo" => Some(BO.into()),
            _ => None,
        }),
        bot_check: Arc::new(|p: &str| p == PROOF),
    };
    let cm = Comments::new(store, ports).with_limiter(Limiter::new(1000, 60_000, now));
    (cm, clock)
}

/// A one-span plain body.
pub fn text(t: &str) -> Value {
    json!([{ "text": t }])
}

pub fn new(node: &str, parent: Option<&str>, author: &str, body: Value) -> NewComment {
    NewComment {
        node: node.into(),
        parent: parent.map(Into::into),
        author: author.into(),
        body,
        proof: PROOF.into(),
    }
}

/// Post a plain comment as ADA; panics on refusal.
pub fn say(c: &Comments, node: &str, parent: Option<&str>, t: &str) -> String {
    c.post(&new(node, parent, ADA, text(t))).unwrap()
}
