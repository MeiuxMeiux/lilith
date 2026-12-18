//! The pure log parser, conventional-commit drafting and release grouping.

use lilith_plugin_changelog::conv::{draft, is_card};
use lilith_plugin_changelog::parse::{parse, Commit, LogError, MAX_LOG};
use lilith_plugin_changelog::release::{group, version_key, ymd, UNRELEASED};
use lilith_plugin_changelog::Kind;

fn commit(subject: &str, body: &str) -> Commit {
    Commit {
        hash: "abcdef0123456789".into(),
        subject: subject.into(),
        body: body.into(),
        ..Commit::default()
    }
}

#[test]
fn parses_records_tags_dates_and_bodies() {
    let log = "commit abcdef0\nRefs: tag: v1.0.0, HEAD -> main\nDate: 86400\n\n    feat: a\n\n    line\x07two\n";
    let c = parse(log).unwrap();
    assert_eq!(c.len(), 1);
    assert_eq!(
        (c[0].tags.clone(), c[0].date),
        (vec!["v1.0.0".to_string()], 86400)
    );
    assert_eq!(
        (c[0].subject.as_str(), c[0].body.as_str()),
        ("feat: a", "linetwo")
    );
    assert_eq!(parse("junk\n"), Err(LogError::Malformed(1)));
    assert_eq!(parse(&" ".repeat(MAX_LOG + 1)), Err(LogError::TooLarge));
    assert_eq!(parse("").unwrap(), vec![]);
}

#[test]
fn conventional_commits_map_to_kinds() {
    let k = |s: &str, b: &str| draft(&commit(s, b)).map(|d| d.kind);
    assert_eq!(k("feat: x", ""), Some(Kind::Feat));
    assert_eq!(k("fix(ui): x", ""), Some(Kind::Fix));
    assert_eq!(k("perf: x", ""), Some(Kind::Perf));
    assert_eq!(k("refactor!: x", ""), Some(Kind::Breaking));
    assert_eq!(k("chore: x", "BREAKING CHANGE: y"), Some(Kind::Breaking));
    assert_eq!(k("chore: x", ""), None);
    assert_eq!(k("feat:x", ""), None);
    assert_eq!(k("feat(a b): x", ""), None);
    assert_eq!(k("Merge branch 'x'", ""), None);
    let d = draft(&commit("feat(NOC-7): x", "Card: NOC-8, junk, NOC-7")).unwrap();
    assert_eq!(
        (d.scope.as_str(), d.cards),
        ("", vec!["NOC-7".into(), "NOC-8".into()])
    );
    assert_eq!(d.id, "abcdef012345");
}

#[test]
fn card_ids_and_versions() {
    assert!(is_card("NOC-12") && is_card("M8-05c") && is_card("C6-07"));
    assert!(!is_card("noc-1") && !is_card("NOC-") && !is_card("NOC-12ab") && !is_card("ui"));
    assert!(version_key("v1.2.3").unwrap() > version_key("v1.2.3-rc.1").unwrap());
    assert!(version_key("v1.10.0").unwrap() > version_key("v1.9.9").unwrap());
    assert_eq!(version_key("latest"), None);
    assert_eq!(version_key("v1.2"), None);
    assert_eq!(ymd(0), "1970-01-01");
    assert_eq!(ymd(951_782_400), "2000-02-29");
}

#[test]
fn groups_by_tag_newest_first() {
    let mut a = commit("feat: new", "");
    a.hash = "1111111".into();
    let mut b = commit("fix: tagged", "");
    (b.hash, b.tags) = ("2222222".into(), vec!["nightly".into(), "v0.3.0".into()]);
    let rels = group(&[a, b]);
    let v: Vec<&str> = rels.iter().map(|r| r.version.as_str()).collect();
    assert_eq!(v, [UNRELEASED, "v0.3.0"]);
    assert_eq!(rels[1].drafts[0].text, "tagged");
}
