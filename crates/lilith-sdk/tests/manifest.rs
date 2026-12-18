//! plugin.toml schema: versions, kinds, unknown fields, `[extra]`, egress and budget.

mod common;

use common::{manifest_with, MANIFEST};
use lilith_sdk::{ApiVersion, Compat, Error, Manifest, Warning, API};

#[test]
fn nocturne_fixture_parses_clean() {
    let (m, warnings) = Manifest::parse(MANIFEST).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(m.id, "nocturne-guestbook");
    assert_eq!(m.table_prefix(), "nocturne_guestbook_");
    assert_eq!(m.egress["mail:send"], vec!["mail.nocturne.example"]);
    let extra = m.extra.unwrap();
    assert_eq!(extra["accent"].as_str(), Some("moonlight"));
}

#[test]
fn sdk_major_matches_kernel() {
    assert_eq!(API.major, lilith_kernel::PLUGIN_API);
}

#[test]
fn unknown_kind_loads_with_warning() {
    let (m, w) = Manifest::parse(manifest_with("kind = \"feature\"", "kind = \"oracle\"")).unwrap();
    assert_eq!(m.kind, "oracle");
    assert!(matches!(&w[..], [Warning::UnknownKind { plugin, kind }]
        if plugin == "nocturne-guestbook" && kind == "oracle"));
}

#[test]
fn newer_minor_loads_with_warning() {
    let (_, w) = Manifest::parse(manifest_with("api = \"1.0\"", "api = \"1.7\"")).unwrap();
    assert!(matches!(&w[..], [Warning::NewerMinor { found, .. }] if found.minor == 7));
    assert!(w[0].to_string().contains("nocturne-guestbook"));
}

#[test]
fn newer_major_is_refused() {
    let err = Manifest::parse(manifest_with("api = \"1.0\"", "api = \"2.0\"")).unwrap_err();
    assert!(matches!(err, Error::Api { ref plugin, .. } if plugin == "nocturne-guestbook"));
    assert!(err.to_string().contains("nocturne-guestbook"));
}

#[test]
fn api_parsing_and_compat() {
    for bad in ["1", "1.", ".1", "1.0.0", "+1.0", "a.b", ""] {
        assert_eq!(ApiVersion::parse(bad), None, "{bad}");
    }
    let v = |s| ApiVersion::parse(s).unwrap();
    assert_eq!(v("1.0").compat(v("1.2")), Compat::Ok);
    assert_eq!(v("1.3").compat(v("1.2")), Compat::NewerMinor);
    assert_eq!(v("0.9").compat(v("1.2")), Compat::Incompatible);
    let bad = Manifest::parse(manifest_with("api = \"1.0\"", "api = \"one\"")).unwrap_err();
    assert!(matches!(bad, Error::Invalid { .. }));
}

#[test]
fn unknown_top_level_field_is_refused() {
    let text = manifest_with("kind = \"feature\"", "kind = \"feature\"\ncolour = \"red\"");
    assert!(matches!(Manifest::parse(text), Err(Error::Manifest(e)) if e.contains("colour")));
    let budget = manifest_with("default_cap = 0", "default_cap = 0, hard = true");
    assert!(Manifest::parse(budget).is_err());
}

#[test]
fn egress_needs_a_declared_capability() {
    let text = manifest_with("\"mail:send\" = [", "\"art:gen\" = [");
    let err = Manifest::parse(text).unwrap_err();
    assert!(err.to_string().contains("art:gen"), "{err}");
}

#[test]
fn budget_default_cap_must_be_zero() {
    let text = manifest_with("default_cap = 0", "default_cap = 5");
    assert!(matches!(Manifest::parse(text), Err(Error::Invalid { .. })));
}

#[test]
fn bad_ids_are_refused() {
    for id in ["", "Nocturne", "9lives", "noc--turne", "noc-", "noc_turne"] {
        let text = manifest_with("id = \"nocturne-guestbook\"", &format!("id = \"{id}\""));
        assert!(
            matches!(Manifest::parse(text), Err(Error::Manifest(_))),
            "{id}"
        );
    }
}
