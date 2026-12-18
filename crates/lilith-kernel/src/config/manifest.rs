//! BETA-NEW-01: a generated product's `lilith.toml` is its manifest (`[product]` names and
//! plugins, `[paths].data`, `[vault]`, `[budgets]` with `storage_usd`). This maps that shape
//! onto the flat config keys so the server boots on it. A flat config (top-level `name`)
//! passes through untouched.

use toml::{Table, Value};

/// `[product]` keys that are flat config keys; the rest (profile, organs) are the
/// scaffold's own and stay out of the server config.
const FROM_PRODUCT: [&str; 7] = [
    "name", "title", "slug", "domain", "plugins", "skin", "targets",
];

/// The flat table for a manifest; `t` itself when it is already flat or not a manifest.
pub(super) fn flatten(t: Table) -> Table {
    let Some(Value::Table(product)) = t.get("product") else {
        return t;
    };
    if t.contains_key("name") {
        return t;
    }
    let mut out = Table::new();
    for k in FROM_PRODUCT {
        if let Some(v) = product.get(k) {
            out.insert(k.into(), v.clone());
        }
    }
    let data = t.get("paths").and_then(|p| p.get("data")).cloned();
    if let Some(d) = data {
        out.insert("data_dir".into(), d);
    }
    for (k, v) in t {
        match (k.as_str(), v) {
            ("product" | "paths" | "vault", _) => {}
            ("budgets", Value::Table(mut b)) => {
                if let Some(s) = b.remove("storage_usd") {
                    b.entry("bucket_usd").or_insert(s);
                }
                out.insert(k, Value::Table(b));
            }
            (_, v) => {
                out.entry(k).or_insert(v);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::config::from_str;
    use std::path::Path;

    const MANIFEST: &str = "[product]\nname = \"nocturne\"\ntitle = \"Nocturne\"\n\
        domain = \"nocturne.example\"\nskin = \"vesper\"\nplugins = [\"content\"]\n\
        targets = [\"web\"]\nprofile = \"site\"\norgans = [\"server\"]\n\
        [paths]\nserver = \"apps/server\"\ndata = \"var\"\n[storage]\nbackend = \"local\"\n\
        [vault]\nsource = \"panel\"\n[budgets]\nart_usd = 0\nstorage_usd = 2\n";

    #[test]
    fn a_product_manifest_loads_as_config_without_warnings() {
        let l = from_str(MANIFEST, Path::new("/p")).expect("manifest");
        let c = &l.config;
        assert_eq!((c.name.as_str(), c.slug.as_str()), ("nocturne", "nocturne"));
        assert_eq!(c.display_name(), "Nocturne", "title wins (DOGFOOD-02)");
        assert_eq!(c.domain.as_deref(), Some("nocturne.example"));
        assert_eq!(
            (c.plugins.clone(), c.targets.clone()),
            (vec!["content".into()], vec!["web".into()])
        );
        assert_eq!(c.budgets.bucket_usd, 2.0);
        assert_eq!(l.data.root(), Path::new("/p/var"));
        assert!(l.warnings.is_empty(), "{:?}", l.warnings);
    }

    #[test]
    fn a_flat_config_wins_over_a_stray_product_table() {
        let l =
            from_str("name = \"Flat\"\n[product]\nname = \"x\"\n", Path::new(".")).expect("flat");
        assert_eq!(l.config.name, "Flat");
        assert_eq!(l.config.display_name(), "Flat", "no title = name");
        assert_eq!(l.warnings.len(), 1, "{:?}", l.warnings);
    }

    #[test]
    fn a_blank_title_falls_back_to_the_name() {
        let l = from_str("name = \"nocturne\"\ntitle = \" \"\n", Path::new(".")).expect("t");
        assert_eq!(
            (l.config.title.clone(), l.config.display_name()),
            (None, "nocturne")
        );
    }
}
