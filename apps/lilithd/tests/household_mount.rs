//! DD-02W: lilithd wires the household plugin behind feature `household` (off by default).
//! Off = not compiled in: `/p/household` answers 404 and no `household_` table exists.
//! On = registered but disabled (404, still no tables) until a product enables it; then a
//! Nocturne guardian adds a dependent through the real host, seals notes through the
//! vault, and only that guardian sees the row. With `waivers` too, the guardian may sign
//! for the dependent and nobody else may.

use crate::rig;

use rig::Rig;

const TABLES: &str =
    "SELECT COUNT(*) FROM sqlite_master WHERE name LIKE 'household\\_%' ESCAPE '\\'";

fn count(r: &Rig, q: &str) -> i64 {
    let store = &r.booted.state.store;
    store.read(|c| Ok(c.one::<(i64,)>(q, ())?.0)).unwrap()
}

#[cfg(not(feature = "household"))]
#[tokio::test]
async fn feature_off_is_no_routes_and_no_tables() {
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    assert!(
        !p.ids().iter().any(|id| id == "household"),
        "not compiled in"
    );
    let owner = r.owner();
    for url in ["/p/household/ping", "/p/household/api/me"] {
        let (code, _, _) = r.call("GET", url, Some(&owner), false, None).await;
        assert_eq!(code, 404, "{url}");
    }
    assert_eq!(count(&r, TABLES), 0, "household tables without the feature");
}

#[cfg(feature = "household")]
#[tokio::test]
async fn a_nocturne_guardian_owns_a_dependent() {
    use rig::parse;
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    assert!(p.ids().iter().any(|id| id == "household"), "registered");
    assert!(!p.is_enabled("household").unwrap(), "off until enabled");
    let (code, _, _) = r.call("GET", "/p/household/ping", None, false, None).await;
    assert_eq!(code, 404, "disabled = 404");
    assert_eq!(count(&r, TABLES), 0, "disabled = no tables");
    p.enable("household").unwrap();
    assert!(count(&r, TABLES) > 0, "enabled = migrated");
    let owner = r.owner();
    let member = r.editor(&owner);
    let kid = r#"{"display_name":"Nocturne Kid","birth_year":2017,"has_allergy":true}"#;
    let add = "/p/household/api/dependents";
    let (code, _, t) = r.call("POST", add, Some(&member), false, Some(kid)).await;
    assert_eq!(code, 403, "CSRF guards writes: {t}");
    let (code, _, t) = r.call("POST", add, Some(&member), true, Some(kid)).await;
    assert_eq!(code, 200, "{t}");
    let id = parse(&t)["id"].as_str().unwrap().to_string();
    let notes = format!("/p/household/api/dependents/{id}/notes");
    let body = r#"{"notes":"Nocturne-carries an inhaler"}"#;
    let (code, _, t) = r.call("PUT", &notes, Some(&member), true, Some(body)).await;
    assert_eq!(code, 200, "sealed through the vault: {t}");
    let q = "SELECT COUNT(*) FROM household_dependents WHERE notes_sealed IS NOT NULL \
             AND instr(CAST(notes_sealed AS TEXT), 'inhaler') = 0";
    assert_eq!(count(&r, q), 1, "sealed column holds no plaintext");
    let (code, _, t) = r
        .call("GET", "/p/household/api/me", Some(&member), false, None)
        .await;
    assert_eq!(code, 200, "{t}");
    assert!(t.contains(&id) && !t.contains("inhaler"), "{t}");
    let (code, _, t) = r
        .call("GET", "/p/household/api/me", Some(&owner), false, None)
        .await;
    assert_eq!(code, 200, "{t}");
    assert!(!t.contains(&id), "another guardian never sees the row: {t}");
    #[cfg(feature = "waivers")]
    sign_for(&r, &owner, &member, &id).await;
}

/// With waivers: the guardian signs for their dependent; another member may not.
#[cfg(all(feature = "household", feature = "waivers"))]
async fn sign_for(r: &Rig, owner: &rig::Who, member: &rig::Who, kid: &str) {
    use rig::parse;
    r.booted.state.plugins.enable("waivers").unwrap();
    let doc = r#"{"slug":"night-run","title":"Nocturne night run release"}"#;
    let (code, _, t) = r
        .call("POST", "/p/waivers/api/docs", Some(owner), true, Some(doc))
        .await;
    assert_eq!(code, 200, "{t}");
    let did = parse(&t)["id"].as_str().unwrap().to_string();
    let url = format!("/p/waivers/api/admin/docs/{did}/versions");
    let draft = r#"{"body_md":"Nocturne runs are after dark.","valid_days":365}"#;
    let (code, _, t) = r.call("POST", &url, Some(owner), true, Some(draft)).await;
    assert_eq!(code, 200, "{t}");
    let up = r.step_up(owner);
    let publ = format!("{url}/1/publish");
    let (code, _, t) = r.call("POST", &publ, Some(&up), true, Some("{}")).await;
    assert_eq!(code, 200, "{t}");
    let get = "/p/waivers/api/docs/night-run";
    let (code, _, t) = r.call("GET", get, Some(member), false, None).await;
    assert_eq!(code, 200, "{t}");
    assert!(
        t.contains(kid),
        "the dependent is offered to its guardian: {t}"
    );
    let sign = format!(
        r#"{{"n":1,"dependent":"{kid}","typed_name":"Ada Nocturne","sig_path":"M1 1l2 2","initials":{{}}}}"#
    );
    let post = "/p/waivers/api/docs/night-run/sign";
    let (code, _, t) = r.call("POST", post, Some(owner), true, Some(&sign)).await;
    assert_eq!(code, 403, "not this dependent's guardian: {t}");
    let (code, _, t) = r.call("POST", post, Some(member), true, Some(&sign)).await;
    assert_eq!(code, 200, "{t}");
}
