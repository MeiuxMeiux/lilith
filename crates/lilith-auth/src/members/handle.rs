//! Handle rules: NFKC, lowercase, 3-30 of `[a-z0-9_-]`, no edge dash, not reserved,
//! and a confusable skeleton that must be unique (so `n0cturne` cannot shadow `nocturne`).

use unicode_normalization::UnicodeNormalization;

use super::{Error, Result};

/// Handles nobody may take (compared by skeleton, so `adm1n` is reserved too).
pub const RESERVED: &[&str] = &[
    "admin",
    "administrator",
    "owner",
    "root",
    "support",
    "lilith",
    "api",
    "www",
    "mail",
    "help",
    "staff",
    "moderator",
    "mod",
    "system",
    "security",
    "abuse",
    "postmaster",
    "webmaster",
    "hostmaster",
    "noreply",
    "no-reply",
    "null",
    "undefined",
    "anonymous",
    "deleted",
    "deleted-user",
    "me",
    "settings",
    "login",
    "signup",
    "auth",
    "account",
    "official",
    "team",
    "billing",
    "status",
    "static",
    "assets",
    "cdn",
    "app",
];

/// A checked handle and its confusable skeleton.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handle {
    pub handle: String,
    pub skeleton: String,
}

/// Normalize and check `raw`. Uniqueness is checked against the database by the caller.
pub fn parse(raw: &str) -> Result<Handle> {
    let h: String = raw.trim().nfkc().collect::<String>().to_lowercase();
    let n = h.chars().count();
    if !(3..=30).contains(&n) {
        return Err(Error::BadHandle("3 to 30 characters"));
    }
    if !h
        .chars()
        .all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-'))
    {
        return Err(Error::BadHandle("only a-z, 0-9, _ and -"));
    }
    if h.starts_with('-') || h.ends_with('-') {
        return Err(Error::BadHandle("no leading or trailing dash"));
    }
    let skeleton = skeleton(&h);
    if RESERVED.iter().any(|r| skeleton == self::skeleton(r)) {
        return Err(Error::Reserved);
    }
    Ok(Handle {
        handle: h,
        skeleton,
    })
}

/// Fold look-alikes onto one form: digits and letters that read alike, multi-letter
/// look-alikes (`rn` ~ `m`, `vv` ~ `w`, `cl` ~ `d`), and `_` ~ `-`; separators dropped.
pub fn skeleton(h: &str) -> String {
    let folded: String = h
        .chars()
        .filter_map(|c| match c {
            '0' => Some('o'),
            '1' | 'i' | 'j' => Some('l'),
            '2' => Some('z'),
            '3' => Some('e'),
            '4' => Some('a'),
            '5' => Some('s'),
            '6' | '9' => Some('g'),
            '7' => Some('t'),
            '8' => Some('b'),
            'u' => Some('v'),
            '_' | '-' => None,
            c => Some(c),
        })
        .collect();
    folded
        .replace("rn", "m")
        .replace("vv", "w")
        .replace("cl", "d")
}
