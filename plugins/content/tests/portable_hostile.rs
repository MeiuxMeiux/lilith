//! C6-09 hostile import folders: ../ names, symlinks (file and folder), oversize files,
//! non-slug names, lying front matter, orphans, raw <script>, unknown blocks and
//! unlisted embeds are refused or neutralized.

mod common;

use common::port::{doc, install, put};
use lilith_plugin_content::{render, RenderCfg};
use serde_json::json;

#[test]
fn hostile_folder_is_refused_or_neutralized() {
    let tmp = tempfile::tempdir().unwrap();
    let (a, dir) = (install(), tmp.path().join("evil"));
    let outside = tmp.path().join("secret.json");
    std::fs::write(&outside, b"{}").unwrap();
    let bad = json!([
        {"kind": "rich_text", "spans": [{"text": "<script>alert(1)</script>"}], "html": "<script>x</script>"},
        {"kind": "raw_html", "html": "<script>alert(2)</script>"},
        {"kind": "embed", "url": "https://evil.example/v/x1", "title": "<script>"},
        {"kind": "columns", "columns": [[{"kind": "columns", "columns": [[{"kind": "columns", "columns":
            [[{"kind": "columns", "columns": [[{"kind": "columns", "columns": [[]]}]]}]]}]]}]]}
    ]);
    put(
        &dir,
        "page",
        &doc("01EVILPAGE", "page", "", "page", "published", 0, bad),
    );
    // Front matter claims a path outside its file; names that are not slugs; a symlink.
    put(
        &dir,
        "liar",
        &doc("01EVILLIAR", "page", "..", "liar", "draft", 0, json!([])),
    );
    std::fs::write(dir.join("..json"), b"{}").unwrap();
    std::fs::write(dir.join("notes.txt"), b"hi").unwrap();
    std::fs::create_dir(dir.join("a b")).unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("link.json")).unwrap();
    std::os::unix::fs::symlink(tmp.path(), dir.join("up")).unwrap();
    let huge = vec![b' '; (lilith_plugin_content::portable::MAX_FILE + 1) as usize];
    std::fs::write(dir.join("huge.json"), huge).unwrap();
    put(
        &dir,
        "orphan/kid",
        &doc("01EVILKID", "page", "orphan", "kid", "draft", 0, json!([])),
    );

    let r = a.port.import(&dir).unwrap();
    assert_eq!(r.added, ["page"], "{r:?}");
    let mut refused: Vec<_> = r.refused.iter().map(|x| x.path.as_str()).collect();
    refused.sort();
    assert_eq!(
        refused,
        [
            "..json",
            "a b",
            "huge.json",
            "liar",
            "link.json",
            "notes.txt",
            "orphan/kid",
            "up"
        ]
    );

    let body = a.revs.history("01EVILPAGE").unwrap().pop().unwrap().blocks;
    let s = serde_json::to_string(&body).unwrap();
    assert!(!s.contains("\"html\"") && !s.contains("raw_html"), "{s}");
    assert_eq!(body[1]["kind"], "rich_text", "unknown block -> placeholder");
    assert_eq!(body[2]["kind"], "cta", "unlisted embed -> link");
    let cfg = RenderCfg {
        embed_hosts: vec!["evil.example".into()],
        ..Default::default()
    };
    let html = render(&body, &cfg);
    assert!(!html.to_lowercase().contains("<script"), "{html}");
    assert!(html.contains("&lt;script&gt;"), "text stays text: {html}");
    assert!(!html.contains("<iframe"), "{html}");
    assert!(a.port.import(&tmp.path().join("missing")).is_err());
    assert!(a.port.import(&outside).is_err(), "a file is not a folder");
}
