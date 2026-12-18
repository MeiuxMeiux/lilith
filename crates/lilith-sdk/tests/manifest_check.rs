//! Q13-02c: `requires`, `secrets`, `settings` refusals (one test each, the error names
//! the field) and every shipped `plugins/*/plugin.toml` still parsing.

use lilith_sdk::{Error, Manifest};

const BASE: &str = "id = \"nocturne-chat\"\nname = \"Chat\"\nversion = \"0.1.0\"\n\
                    api = \"1.0\"\nkind = \"feature\"\n";

fn parse(extra: &str) -> Result<Manifest, Error> {
    Manifest::parse(&format!("{BASE}{extra}")).map(|(m, _)| m)
}

/// `extra` is refused as `Error::Invalid` whose reason starts with `field`.
fn refused(extra: &str, field: &str) {
    match parse(extra) {
        Err(Error::Invalid { plugin, reason }) => {
            assert_eq!(plugin, "nocturne-chat");
            assert!(reason.starts_with(field), "{extra:?} -> {reason}");
        }
        other => panic!("{extra:?} not refused: {other:?}"),
    }
}

fn arr(key: &str, items: &[String]) -> String {
    let q: Vec<String> = items.iter().map(|s| format!("{s:?}")).collect();
    format!("{key} = [{}]\n", q.join(", "))
}

const HOSTILE: &[&str] = &[
    "",
    "..",
    "../mail",
    "/etc/passwd",
    "a/b",
    "a\\\\b",
    "a\\u0000b",
    "Mail",
    "mail ",
    ".x",
];

#[test]
fn good_lists_parse() {
    let m = parse(
        "requires = [\"mail\", \"content\"]\nsecrets = [\"chat_token\", \"v2.key\"]\n\
         settings = \"settings.schema.json\"\n",
    )
    .unwrap();
    assert_eq!(m.requires, ["mail", "content"]);
    assert_eq!(m.settings.as_deref(), Some("settings.schema.json"));
}

#[test]
fn requires_bad_id_refused() {
    for h in HOSTILE.iter().chain(&["chat_bot", "a--b", "a-", "9lives"]) {
        refused(&format!("requires = [\"{h}\"]\n"), "requires[0]");
    }
    refused(
        &format!("requires = [\"{}\"]\n", "a".repeat(49)),
        "requires[0]",
    );
}

#[test]
fn requires_duplicate_self_and_count_refused() {
    refused("requires = [\"mail\", \"mail\"]\n", "requires[1]");
    refused("requires = [\"nocturne-chat\"]\n", "requires[0]");
    let many: Vec<String> = (0..65).map(|i| format!("p{i}")).collect();
    refused(&arr("requires", &many), "requires:");
    assert!(
        parse(&arr("requires", &many[..64])).is_ok(),
        "64 is the cap"
    );
}

#[test]
fn secrets_bad_name_refused() {
    // A secret may be 1-3 '/'-joined name segments (vault grant prefix): `a/b` is fine.
    let more = ["a/b/c/d", "a//b", "x/", "sms/../x", "Sms/x"];
    for h in HOSTILE.iter().filter(|h| **h != "a/b").chain(&more) {
        refused(&format!("secrets = [\"{h}\"]\n"), "secrets[0]");
    }
    assert!(parse("secrets = [\"sms/twilio_basic\", \"a/b/c\"]\n").is_ok());
    refused(
        &format!("secrets = [\"{}\"]\n", "k".repeat(49)),
        "secrets[0]",
    );
}

#[test]
fn secrets_duplicate_and_count_refused() {
    refused("secrets = [\"chat_token\", \"chat_token\"]\n", "secrets[1]");
    let many: Vec<String> = (0..65).map(|i| format!("k{i}")).collect();
    refused(&arr("secrets", &many), "secrets:");
    assert!(parse(&arr("secrets", &many[..64])).is_ok(), "64 is the cap");
}

#[test]
fn settings_path_refused() {
    for h in HOSTILE.iter().chain(&["schema/settings.json", "a..json"]) {
        refused(&format!("settings = \"{h}\"\n"), "settings");
    }
}

#[test]
fn every_shipped_plugin_toml_parses() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins");
    let mut n = 0;
    for e in std::fs::read_dir(root).unwrap() {
        let p = e.unwrap().path().join("plugin.toml");
        if let Ok(text) = std::fs::read_to_string(&p) {
            Manifest::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            n += 1;
        }
    }
    assert!(n >= 16, "found only {n} plugin.toml files");
}
