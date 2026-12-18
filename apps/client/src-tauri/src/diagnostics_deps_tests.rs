//! BETA-APP-02 condition: the doctor sources diagnostics.rs includes by #[path] stay
//! std + serde_json only (no other crate, no `crate::` reach), or this fails.

use std::path::Path;

use crate::diagnostics::INCLUDED;

/// Root path segments (`name::`) a line uses that start lowercase: crate names, `std`.
fn roots(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (i, _) in src.match_indices("::") {
        let head = &src[..i];
        let start = head
            .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .map_or(0, |j| j + 1);
        let word = &head[start..];
        let preceded_by_path = head[..start].ends_with("::");
        if !preceded_by_path && word.starts_with(|c: char| c.is_ascii_lowercase()) {
            out.push(word.to_string());
        }
    }
    out
}

/// Roots that are not dependencies: std, serde_json, paths, primitives, rustfmt::skip.
#[rustfmt::skip]
const LOCAL_ROOTS: &[&str] = &[
    "std", "serde_json", "super", "self", "rustfmt", "u8", "u16", "u32", "u64", "usize",
    "i32", "i64", "isize", "char", "str", "bool",
];

#[test]
fn the_included_doctor_sources_stay_std_and_serde_json_only() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    for rel in INCLUDED {
        let src = std::fs::read_to_string(root.join(rel)).unwrap();
        // Their own submodules (`mod json;`) count as local.
        let own: Vec<&str> = src
            .lines()
            .filter_map(|l| l.trim().strip_prefix("mod ")?.strip_suffix(';'))
            .collect();
        for r in roots(&src) {
            assert!(
                LOCAL_ROOTS.contains(&r.as_str()) || own.contains(&r.as_str()),
                "{rel} now uses `{r}::`; the client includes it by #[path] (std + serde_json only)"
            );
        }
    }
    assert_eq!(
        roots("use toml::Table; Vec::new(); std::io::x"),
        ["toml", "std"]
    );
}
