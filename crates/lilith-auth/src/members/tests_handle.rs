//! Handle rules, as a table: shape, normalization, reserved names, confusables.

use super::handle::{parse, skeleton};
use super::Error;

#[test]
fn handle_table() {
    // (input, Ok(normalized) or the expected refusal kind)
    let ok: &[(&str, &str)] = &[
        ("nocturne", "nocturne"),
        ("  Nocturne_Fan  ", "nocturne_fan"),
        ("moon-light", "moon-light"),
        ("abc", "abc"),
        (
            "a23456789012345678901234567890",
            "a23456789012345678901234567890",
        ),
        ("ｎｏｃｔｕｒｎｅ２", "nocturne2"), // fullwidth folds under NFKC
        ("_under_", "_under_"),
    ];
    for (raw, want) in ok {
        let h = parse(raw).unwrap_or_else(|e| panic!("{raw:?}: {e}"));
        assert_eq!(&h.handle, want, "{raw:?}");
    }
    let shape: &[&str] = &[
        "ab",
        "a234567890123456789012345678901",
        "-dash",
        "dash-",
        "has space",
        "dot.ted",
        "emoji🌙",
        "nосturne", // Cyrillic о and с: not [a-z] after NFKC
        "",
    ];
    for raw in shape {
        assert!(matches!(parse(raw), Err(Error::BadHandle(_))), "{raw:?}");
    }
    let reserved: &[&str] = &[
        "admin",
        "ADMIN",
        "owner",
        "root",
        "support",
        "lilith",
        "api",
        "www",
        "adm1n",
        "r00t",
        "0wner",
        "supp0rt",
        "1ilith",
        "ａｄｍｉｎ",
        "a_d_m_i_n",
        "no-reply",
    ];
    for raw in reserved {
        assert!(matches!(parse(raw), Err(Error::Reserved)), "{raw:?}");
    }
}

#[test]
fn confusables_share_a_skeleton() {
    let same: &[(&str, &str)] = &[
        ("nocturne", "n0cturne"),
        ("nocturne", "nocturn3"),
        ("modern", "rnodern"),
        ("willow", "vvillow"),
        ("lune", "1une"),
        ("lune", "iune"),
        ("moon_light", "moon-light"),
        ("moonlight", "moon_light"),
        ("dawn", "clawn"),
    ];
    for (a, b) in same {
        assert_eq!(skeleton(a), skeleton(b), "{a} vs {b}");
    }
    assert_ne!(skeleton("nocturne"), skeleton("nocturnal"));
    assert_ne!(skeleton("moon"), skeleton("noon"));
}
