//! DS-56: the artist brief fills the kit's `{{fill:<field>}}` markers and `lilith kit check`
//! lists what is left. A full Nocturne brief leaves none; no brief leaves every field, each
//! listed once with its file:line; mix URLs must be share URLs of a content embed provider
//! (DS-05); the brief holds no secrets (mailbox NAME only, unknown keys refused).
mod common;
use common::*;
use lilith_plugin_content::blocks::embed_providers::PROVIDERS;
use lilith_plugin_content::portable::fixture;
use std::path::{Path, PathBuf};

const EXAMPLE: &str = include_str!("../../../templates/kits/artist/brief.example.toml");

fn brief(t: &Path, text: &str) -> PathBuf {
    let p = t.join("brief.toml");
    std::fs::write(&p, text).expect("brief");
    p
}

fn run_brief(t: &Path, text: &str) -> (i32, serde_json::Value, PathBuf) {
    let (b, dir) = (brief(t, text), t.join("site-out"));
    let (code, v) = new_json(&dir, &["--brief", b.to_str().expect("utf8")]);
    (code, v, dir)
}

fn check(dir: &Path) -> (i32, serde_json::Value) {
    let out = lilith(&["kit", "check", dir.to_str().expect("utf8"), "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json envelope");
    (out.status.code().unwrap_or(-1), v)
}

#[test]
fn full_brief_leaves_no_placeholders_and_every_page_publishes() {
    let t = tempfile::tempdir().expect("tempdir");
    let (code, v, dir) = run_brief(t.path(), EXAMPLE);
    assert_eq!(code, 0, "{v}");
    let (code, v) = check(&dir);
    assert_eq!(code, 0, "{v}");
    assert_eq!(
        v["schema"].as_str().map(|s| s.contains("kit-check")),
        Some(true),
        "{v}"
    );
    assert_eq!(v["data"]["unfilled"], 0, "{v}");
    let docs = fixture::docs(&dir.join("site")).expect("pages parse");
    assert!(
        docs.iter().all(|d| d.status == "published"),
        "a page stayed draft"
    );
    let mixes = docs.iter().find(|d| d.slug == "mixes").expect("mixes");
    assert_eq!(mixes.body[0]["mixes"][0]["title"], "Night Shift 01");
    let read = |p: &str| std::fs::read_to_string(dir.join(p)).expect(p);
    let s: toml::Table = read("site/settings/socials.toml")
        .parse()
        .expect("socials toml");
    assert!(s["socials"]["soundcloud"]
        .as_str()
        .is_some_and(|u| u.starts_with("https://")));
    assert!(read("site/pages/links.toml").contains("label = \"YouTube\""));
    assert!(read("site/pages/about.toml").contains("mixed live."));
    assert!(read("site/pages/book.toml").contains("booking@nocturne.example"));
}

#[test]
fn no_brief_lists_every_field_once_with_file_and_line() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("bare");
    assert_eq!(new_json(&dir, &["--kit", "artist"]).0, 0);
    let (code, v) = check(&dir);
    assert_eq!(code, 3, "unfilled needs a human: {v}");
    let fields = v["data"]["fields"].as_array().expect("fields");
    let names: Vec<&str> = fields.iter().filter_map(|f| f["field"].as_str()).collect();
    assert_eq!(names, ["bio", "mixes", "press", "socials", "tagline"]);
    for f in fields {
        for at in f["at"].as_array().expect("at") {
            let (file, line) = at
                .as_str()
                .and_then(|a| a.rsplit_once(':'))
                .expect("file:line");
            let text = std::fs::read_to_string(dir.join(file)).expect(file);
            let n: usize = line.parse().expect("line number");
            let want = format!("{{{{fill:{}}}}}", f["field"].as_str().unwrap_or(""));
            assert!(
                text.lines().nth(n - 1).is_some_and(|l| l.contains(&want)),
                "{at}"
            );
        }
    }
    let docs = fixture::docs(&dir.join("site")).expect("pages parse");
    let about = docs.iter().find(|d| d.slug == "about").expect("about");
    assert_eq!(
        about.status, "draft",
        "a page with a marker never publishes"
    );
}

#[test]
fn mix_urls_must_be_embed_provider_share_urls() {
    let t = tempfile::tempdir().expect("tempdir");
    let good = "https://soundcloud.com/nocturne-example/night-shift-01";
    for bad in [
        "https://example.com/a/b",
        "http://soundcloud.com/a/b",
        "https://soundcloud.com/",
    ] {
        let (code, v, _) = run_brief(t.path(), &EXAMPLE.replace(good, bad));
        assert_eq!(code, 2, "{bad}: {v}");
        let ids: Vec<&str> = PROVIDERS.iter().map(|p| p.id).collect();
        assert!(
            v.to_string().contains(&ids.join(", ")),
            "same list as DS-05: {v}"
        );
    }
    for (i, host) in PROVIDERS.iter().flat_map(|p| p.hosts).enumerate() {
        let tt = t.path().join(format!("h{i}"));
        std::fs::create_dir(&tt).expect("dir");
        let (code, v, _) = run_brief(&tt, &EXAMPLE.replace(good, &format!("https://{host}/a/b")));
        assert_eq!(code, 0, "{host}: {v}");
    }
}

#[test]
fn brief_holds_no_secrets_and_needs_the_artist_kit() {
    let t = tempfile::tempdir().expect("tempdir");
    let mailbox = "booking_mailbox = \"booking\"";
    let cases = [
        EXAMPLE.replace(mailbox, "booking_mailbox = \"booking@nocturne.example\""),
        EXAMPLE.replace(mailbox, "smtp_password = \"hunter2\""),
        EXAMPLE.replace("kit = \"artist\"\n", ""),
    ];
    for text in &cases {
        let (code, v, dir) = run_brief(t.path(), text);
        assert_eq!(code, 2, "{v}");
        assert!(!dir.exists(), "a usage error writes nothing");
    }
    let (code, v, dir) = run_brief(
        t.path(),
        &EXAMPLE.replace(mailbox, "booking_mailbox = \"gigs\""),
    );
    assert_eq!(code, 0, "{v}");
    let book = std::fs::read_to_string(dir.join("site/pages/book.toml")).expect("book");
    assert!(book.contains("mailto:gigs@nocturne.example"), "{book}");
}
