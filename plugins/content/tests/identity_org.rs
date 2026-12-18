//! OH-29: identity gains tagline, what_is, owner_name and logo_media, and kind takes
//! `Organization` (a project, not a person); each new field can be held unconfirmed.
//! JSON-LD: Organization (and MusicGroup) carry slogan, logo and founder; a Person never
//! gets logo or founder; what_is fills description when seo.description is unset.

use lilith_plugin_content::site::{jsonld, Settings};
use serde_json::{json, Value};

const NEW: &[&str] = &["tagline", "what_is", "owner_name", "logo_media"];
const O: &str = "https://nocturne.test";

fn identity(extra: Value) -> Value {
    let mut id = json!({
        "name": "Nocturne", "kind": "Organization", "tagline": "Music after midnight",
        "what_is": "A night gallery.", "owner_name": "Ada Night", "logo_media": "/media/logo.svg",
    });
    for (k, v) in extra.as_object().into_iter().flatten() {
        id[k] = v.clone();
    }
    id
}

fn node(settings: Value) -> Value {
    let nodes = jsonld(&Settings::from_value(settings), O, "Nocturne");
    nodes.into_iter().next().expect("identity node")
}

#[test]
fn schema_takes_the_new_identity_fields() {
    let s: Value = serde_json::from_str(include_str!("../settings.schema.json")).unwrap();
    let id = &s["properties"]["identity"]["properties"];
    for f in NEW {
        assert_eq!(id[f]["type"], "string", "identity.{f}");
        assert!(
            id[f]["maxLength"].as_u64().is_some(),
            "identity.{f} bounded"
        );
    }
    let kinds = id["kind"]["enum"].as_array().unwrap();
    assert!(kinds.contains(&json!("Organization")), "{kinds:?}");
    let held = s["properties"]["unconfirmed"]["items"]["enum"]
        .as_array()
        .unwrap();
    for f in NEW {
        assert!(
            held.contains(&json!(format!("identity.{f}"))),
            "unconfirmed {f}"
        );
    }
}

#[test]
fn organization_node_carries_slogan_logo_founder() {
    let n = node(json!({ "identity": identity(json!({})) }));
    assert_eq!(n["@type"], "Organization");
    assert_eq!(n["slogan"], "Music after midnight");
    assert_eq!(n["logo"], format!("{O}/media/logo.svg"));
    assert_eq!(
        n["founder"],
        json!({"@type": "Person", "name": "Ada Night"})
    );
    assert_eq!(
        n["description"], "A night gallery.",
        "what_is fills description"
    );
    let n = node(json!({ "identity": identity(json!({})), "seo": {"description": "Seo."} }));
    assert_eq!(n["description"], "Seo.", "seo.description wins");
}

#[test]
fn person_gets_no_logo_or_founder_and_unconfirmed_stays_out() {
    let n = node(json!({ "identity": identity(json!({"kind": "Person"})) }));
    assert_eq!(n["@type"], "Person");
    assert!(n.get("logo").is_none() && n.get("founder").is_none(), "{n}");
    let held = json!([
        "identity.tagline",
        "identity.owner_name",
        "identity.what_is"
    ]);
    let n = node(json!({ "identity": identity(json!({})), "unconfirmed": held }));
    for k in ["slogan", "founder", "description"] {
        assert!(n.get(k).is_none(), "unconfirmed {k} leaked: {n}");
    }
    let n = node(json!({ "identity": identity(json!({"logo_media": "javascript:x"})) }));
    assert!(n.get("logo").is_none(), "only a site path or https: {n}");
}

#[test]
fn local_business_carries_area_served() {
    // DD-43: a service-area business (a party bus) is a LocalBusiness with areaServed.
    let s: Value = serde_json::from_str(include_str!("../settings.schema.json")).unwrap();
    let id = &s["properties"]["identity"]["properties"];
    assert!(id["kind"]["enum"]
        .as_array()
        .unwrap()
        .contains(&json!("LocalBusiness")));
    let area = json!({"kind": "LocalBusiness", "area_served": "Tampa Bay"});
    let n = node(json!({ "identity": identity(area.clone()) }));
    assert_eq!(n["@type"], "LocalBusiness");
    assert_eq!(n["areaServed"], "Tampa Bay");
    assert_eq!(
        n["founder"]["name"], "Ada Night",
        "a business is an organization"
    );
    let n = node(json!({ "identity": identity(json!({"kind": "Person", "area_served": "X"})) }));
    assert!(
        n.get("areaServed").is_none(),
        "a person serves no area: {n}"
    );
    let held = json!(["identity.area_served"]);
    let n = node(json!({ "identity": identity(area), "unconfirmed": held }));
    assert!(
        n.get("areaServed").is_none(),
        "unconfirmed area leaked: {n}"
    );
}
