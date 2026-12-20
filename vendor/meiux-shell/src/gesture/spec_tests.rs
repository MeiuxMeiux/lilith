// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The shell's own checks on Core's spec and ticket, without a fake Core.

use serde_json::json;

use super::*;

#[test]
fn default_file_name_may_not_carry_a_path() {
    for bad in ["../x.json", "a/b.json", "C:\\x.json", "..", ""] {
        assert!(check(Kind::SaveFile, &json!({"defaultName": bad})).is_err(), "{bad:?}");
    }
    assert!(check(Kind::SaveFile, &json!({"defaultName": "demo-benchmark-1.json"})).is_ok());
}

#[test]
fn open_url_follows_the_link_policy_and_unsupported_kinds_fail() {
    assert!(check(Kind::OpenUrl, &json!({"url": "http://example.com"})).is_err());
    assert!(check(Kind::OpenUrl, &json!({"url": "file:///etc/passwd"})).is_err());
    assert_eq!(
        check(Kind::OpenUrl, &json!({"url": "https://example.com/f"})),
        Ok(Gesture::OpenUrl("https://example.com/f".into()))
    );
    assert!(check(Kind::QuitInstall, &json!({})).is_err());
    assert!(check(Kind::Confirm, &json!({"title": "t", "buttons": ["Cancel"]})).is_err());
}

#[test]
fn tickets_are_path_free() {
    for bad in [
        concat!("/ho", "me/user/a.wav"),
        "C:\\Users\\x\\a.wav",
        "AAAAAAAAAAAAAAAAAAAA/A",
        "AAAAAAAAAAAAAAAAAAAA.A",
        "AAAA",
        "",
    ] {
        assert!(GestureTicket::parse(bad).is_err(), "{bad:?}");
    }
    assert!(GestureTicket::parse("abcdefghijklmnopqrs-_0").is_ok());
}
