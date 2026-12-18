//! The plugin registry for `lilith new` / `lilith add` (DS-02): one table names every
//! plugin a product may list, whether lilithd compiles it behind a cargo feature of the
//! same id, and what it requires. A product's server crate links lilithd with
//! `default-features = false`; each of its plugin features forwards to `lilithd/<id>` and
//! to the features of what it requires, so the product's list decides what is compiled in.
//! A plugin left out has no routes, jobs or tables at all (notes/cli.md).

/// (id, lilithd has a feature `id`, required plugins).
pub type Row = (&'static str, bool, &'static [&'static str]);

/// Every known plugin, in the order `lilith new` prints them.
pub const TABLE: &[Row] = &[
    ("content", true, &[]),
    ("community", true, &["content"]),
    ("desk", true, &["content"]),
    ("mail", true, &[]),
    ("media", true, &[]),
    ("pricing", true, &[]),
    ("intake", true, &["pricing"]),
    ("credits", true, &[]),
    ("commerce", true, &[]),
    ("tickets", true, &[]),
    ("sms", true, &[]),
    ("channels", true, &[]),
    ("releases", true, &[]),
    ("dantalion", true, &[]),
    ("genart", true, &[]),
    ("telemetry", true, &[]),
    ("licensing", true, &[]),
    ("roadmap", true, &[]),
    ("backups", true, &[]),
    ("curtain", true, &[]),
    ("events", true, &[]),
    ("calendar", true, &[]),
    ("changelog", true, &[]),
    ("coin", true, &[]),
    ("runs", true, &[]),
    ("crew", true, &["runs"]),
    ("household", true, &[]),
    ("waivers", true, &[]),
    ("visits", true, &[]),
    ("funnels", true, &[]),
    ("feedback", false, &[]),
    ("explorer", false, &[]),
];

/// lilithd features every product server keeps whatever its plugins (not plugins).
/// REL-09: none; passkeys only (a product opts in to `passphrase` by hand).
pub const HOST: &[&str] = &[];

/// lilithd features that are neither a plugin row nor [`HOST`], each with its reason.
#[cfg(test)]
pub const NOT_PLUGINS: &[(&str, &str)] = &[
    ("default", "the full build's set, not a plugin"),
    (
        "passphrase",
        "opt-in passphrase fallback, off by default since REL-09",
    ),
    (
        "vault-export",
        "owner-only host route, off until the keeper signs off (J2)",
    ),
];

fn row(id: &str) -> Option<&'static Row> {
    TABLE.iter().find(|r| r.0 == id)
}

pub fn known(id: &str) -> bool {
    row(id).is_some()
}

/// Every id, comma separated (the "known:" list of errors).
pub fn list() -> String {
    TABLE.iter().map(|r| r.0).collect::<Vec<_>>().join(", ")
}

/// Direct requirements of `id` (empty when unknown).
pub fn requires(id: &str) -> &'static [&'static str] {
    row(id).map_or(&[], |r| r.2)
}

/// `ids` plus everything they require (transitively); each required plugin is placed
/// before the first plugin that needs it, the rest keep their order.
pub fn closure(ids: &[String]) -> Vec<String> {
    fn visit(id: &str, out: &mut Vec<String>) {
        if out.iter().any(|o| o == id) {
            return;
        }
        for r in requires(id) {
            visit(r, out);
        }
        out.push(id.to_string());
    }
    let mut out = Vec::new();
    for id in ids {
        visit(id, &mut out);
    }
    out
}

/// What `lilith add` (`on`) / `remove` edits: add brings in what `id` requires.
pub fn targets(id: &str, on: bool) -> Vec<String> {
    match on {
        true => closure(&[id.to_string()]),
        false => vec![id.to_string()],
    }
}

/// Why `id` may not be removed while `enabled` stays: a plugin there requires it.
pub fn needed_by(id: &str, enabled: &[String]) -> Option<String> {
    let n = enabled.iter().find(|e| requires(e).contains(&id))?;
    Some(format!("{n} requires {id}; remove {n} first"))
}

/// What product feature `id` turns on: its requirements' features, then `lilithd/<id>`.
pub fn feature(id: &str) -> Vec<String> {
    let mut v: Vec<String> = requires(id).iter().map(|r| r.to_string()).collect();
    if row(id).is_some_and(|r| r.1) {
        v.push(format!("lilithd/{id}"));
    }
    v
}

/// `id = [..]` as one Cargo.toml line.
pub fn feature_line(id: &str) -> String {
    let deps: Vec<String> = feature(id).iter().map(|d| format!("{d:?}")).collect();
    format!("{id} = [{}]\n", deps.join(", "))
}

#[cfg(test)]
#[path = "plugins_tests.rs"]
mod tests;
