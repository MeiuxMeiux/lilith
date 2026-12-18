//! A variant's options map (e.g. size=M, colour=ink), stored as canonical text: sorted
//! `key=value` lines. Keys are `[a-z0-9_]`; values may not hold a newline.

use std::collections::BTreeMap;

use crate::error::{invalid, Result};

/// Variant options; a `BTreeMap` so the stored form is canonical.
pub type Options = BTreeMap<String, String>;

pub(crate) fn encode(o: &Options) -> Result<String> {
    let mut out = String::new();
    for (k, v) in o {
        let key_ok = !k.is_empty()
            && k.len() <= 32
            && k.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if !key_ok {
            return invalid(format!("bad option key {k:?}"));
        }
        if v.contains('\n') || v.len() > 128 {
            return invalid(format!("bad option value for {k}"));
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(k);
        out.push('=');
        out.push_str(v);
    }
    Ok(out)
}

pub(crate) fn decode(s: &str) -> Options {
    s.lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}
