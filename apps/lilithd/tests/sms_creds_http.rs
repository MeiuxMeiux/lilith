//! BURN-LILITH-L1-06 `GET /p/sms/admin/credentials` on the live app (`--features sms`):
//! `sms.manage` read live (member and support 403, signed out 401); off, house,
//! byo-incomplete and byo-ready from saved settings + vault metadata; the key shows as
//! fingerprint + last four only, never the value; the $0 `sms:send` cap; nothing sent.
#![cfg(feature = "sms")]

use crate::rig;
use crate::sms_kit;

use lilithd::wire::sms::creds::BASIC;
use rig::{parse, rig, Rig, Who};
use serde_json::Value;
use sms_kit::{count, member};

const URL: &str = "/p/sms/admin/credentials";
const AC: &str = "ACaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const MG: &str = "MGbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
/// A fake test-only header value (never a real credential).
const SECRET: &str = "Basic bm9jdHVybmUtdGVzdC1vbmx5LWtleQZ9";

fn save(r: &Rig, rev: i64, json: &str) {
    let q = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
             VALUES ('sms', ?1, ?2, 0, 'nocturne-test')";
    let store = &r.booted.state.store;
    store
        .write(|c| c.execute(q, lilith_store::params![rev, json]).map(|_| ()))
        .unwrap();
}

async fn status(r: &Rig, who: &Who) -> (Value, String) {
    let (c, _, text) = r.call("GET", URL, Some(who), false, None).await;
    assert_eq!(c, 200, "{text}");
    (parse(&text), text)
}

#[tokio::test]
async fn staff_only_and_every_mode_in_plain_words_without_the_key() {
    let r = rig();
    let owner = r.owner();
    r.booted.state.plugins.enable("sms").unwrap();
    let admin = member(&r, &owner, "Nocturne Admin", "admin");
    for role in ["member", "support"] {
        let w = member(&r, &owner, &format!("Nocturne {role}"), role);
        assert_eq!(
            r.call("GET", URL, Some(&w), false, None).await.0,
            403,
            "{role}"
        );
    }
    assert_eq!(r.call("GET", URL, None, false, None).await.0, 401);

    let (off, _) = status(&r, &admin).await;
    assert_eq!(
        (off["mode"].as_str(), off["ready"].as_bool()),
        (Some("off"), Some(false))
    );
    assert_eq!(off["missing"][0], "texting is off");
    assert!(off["key"].is_null());
    assert_eq!(off["cap_micros"], 0, "the default sms:send cap is $0");

    save(&r, 1, r#"{"credentials":"house"}"#);
    let (house, _) = status(&r, &admin).await;
    assert_eq!(house["mode"], "house");
    assert!(house["missing"][0].as_str().unwrap().contains("keeper"));

    save(
        &r,
        2,
        &format!(r#"{{"credentials":"byo","account":"{AC}","sender":"555"}}"#),
    );
    let (gaps, _) = status(&r, &admin).await;
    assert_eq!(
        (gaps["mode"].as_str(), gaps["ready"].as_bool()),
        (Some("byo"), Some(false))
    );
    let missing: Vec<&str> = gaps["missing"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(missing.len(), 2, "{missing:?}");
    assert!(
        missing[0].starts_with("sender") && missing[1].contains(BASIC),
        "{missing:?}"
    );

    let meta = r.booted.vault.put(BASIC, SECRET.as_bytes()).unwrap();
    save(
        &r,
        3,
        &format!(r#"{{"credentials":"byo","account":"{AC}","sender":"{MG}"}}"#),
    );
    let (ready, text) = status(&r, &admin).await;
    assert_eq!(
        (ready["ready"].as_bool(), ready["sender"].as_str()),
        (Some(true), Some(MG))
    );
    assert!(ready["missing"].as_array().unwrap().is_empty());
    assert_eq!(ready["key"]["fingerprint"], meta.fingerprint.as_str());
    assert_eq!(ready["key"]["last4"], "eQZ9");
    assert!(
        !text.contains(SECRET) && !text.contains("bm9jdHVybmUtdGVzdC1vbmx5LWtleQ"),
        "{text}"
    );
    assert_eq!(
        count(&r, "SELECT COUNT(*) FROM ledger_entries"),
        0,
        "nothing reserved or sent"
    );
}
