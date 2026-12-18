//! W4-05: Metadata -> Listed, JSON-LD required fields per type, escaping.

use super::ld::{self, Val};
use super::{absolute, ld_date, Kind, Listed, Metadata};

struct Post;
impl Metadata for Post {
    fn title(&self) -> &str {
        "Nocturne </script> notes"
    }
    fn description(&self) -> &str {
        "Night \"quotes\""
    }
    fn canonical(&self) -> String {
        "/journal/first".into()
    }
    fn published(&self) -> Option<i64> {
        Some(1_795_060_380_000)
    }
    fn updated(&self) -> Option<i64> {
        None
    }
    fn kind(&self) -> Kind {
        Kind::Article
    }
}

const BASE: &str = "https://nocturne.example";

#[test]
fn listed_freezes_metadata_and_absolutizes() {
    let l = Listed::of(&Post);
    assert_eq!(l.url(BASE), "https://nocturne.example/journal/first");
    assert_eq!(l.lastmod(), Some(1_795_060_380_000));
    assert_eq!(l.kind().ld_type(), "Article");
    assert_eq!(
        absolute(BASE, "https://cdn.nocturne.example/a"),
        "https://cdn.nocturne.example/a"
    );
    assert_eq!(ld_date(1_795_060_380_000), "2026-11-19T03:53:00Z");
    assert_eq!(ld_date(951_782_400_000), "2000-02-29T00:00:00Z");
}

#[test]
fn every_builder_meets_its_required_fields() {
    let author = ld::person("Nocturne Writer", None);
    let all = [
        ld::organization("Nocturne", BASE, Some("https://nocturne.example/logo.png")),
        ld::website("Nocturne", BASE),
        ld::page(&Post, BASE, Some(author)),
        ld::breadcrumbs(BASE, &[("Home", "/"), ("Journal", "/journal")]),
        ld::person("Nocturne Writer", Some(BASE)),
    ];
    let types: Vec<_> = all.iter().map(|l| l.ty()).collect();
    assert_eq!(
        types,
        [
            "Organization",
            "WebSite",
            "Article",
            "BreadcrumbList",
            "Person"
        ]
    );
    for l in &all {
        assert!(l.missing().is_empty(), "{}: {:?}", l.ty(), l.missing());
        assert!(l
            .to_json()
            .starts_with("{\"@context\":\"https://schema.org\",\"@type\":"));
    }
}

#[test]
fn empty_values_are_reported_missing_not_emitted() {
    assert_eq!(ld::website("", BASE).missing(), ["WebSite.name"]);
    assert_eq!(
        ld::organization("Nocturne", "", None).missing(),
        ["Organization.url"]
    );
    assert_eq!(ld::person("", None).missing(), ["Person.name"]);
    assert_eq!(
        ld::breadcrumbs(BASE, &[]).missing(),
        ["BreadcrumbList.itemListElement"]
    );
    assert_eq!(
        ld::breadcrumbs(BASE, &[("", "/")]).missing(),
        ["ListItem.name"]
    );
    let undated = ld::Ld::new("Article").str("headline", "x").str("url", BASE);
    assert_eq!(undated.missing(), ["Article.datePublished"]);
    assert!(!ld::website("", BASE).to_json().contains("\"name\""));
}

#[test]
fn json_is_escaped_and_nested() {
    let j = ld::page(&Post, BASE, Some(ld::person("N", None))).to_json();
    assert!(!j.contains("</script>"), "{j}");
    assert!(
        j.contains("\\u003c/script>") && j.contains("Night \\\"quotes\\\""),
        "{j}"
    );
    assert!(
        j.contains("\"author\":{\"@type\":\"Person\",\"name\":\"N\"}"),
        "{j}"
    );
    assert!(
        j.contains("\"datePublished\":\"2026-11-19T03:53:00Z\""),
        "{j}"
    );
    let crumbs = ld::breadcrumbs(BASE, &[("Home", "/")]);
    let Some(Val::List(items)) = crumbs.get("itemListElement") else {
        panic!("no items")
    };
    assert_eq!(items.len(), 1);
    assert!(crumbs.to_json().contains("\"position\":1"));
}
