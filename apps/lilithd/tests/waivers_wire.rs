//! DD-04W: lilithd wires the waivers plugin behind feature `waivers` (off by default).
//! Off = not compiled in, `/p/waivers` answers 404. On = registered but disabled until a
//! product enables it; then a Nocturne waiver is published (fresh step-up only), signed
//! by a member through the real host, and its PDF lands in the private copies dir.

use crate::rig;

#[cfg(not(feature = "waivers"))]
#[tokio::test]
async fn feature_off_is_inert() {
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    assert!(!p.ids().iter().any(|id| id == "waivers"), "not compiled in");
    let (code, _, _) = r.call("GET", "/p/waivers/ping", None, false, None).await;
    assert_eq!(code, 404);
}

#[cfg(feature = "waivers")]
#[tokio::test]
async fn a_nocturne_waiver_is_signed_and_its_pdf_stored() {
    use rig::parse;
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    assert!(p.ids().iter().any(|id| id == "waivers"), "registered");
    assert!(!p.is_enabled("waivers").unwrap(), "off until enabled");
    let (code, _, _) = r.call("GET", "/p/waivers/ping", None, false, None).await;
    assert_eq!(code, 404, "disabled = 404");
    p.enable("waivers").unwrap();
    let owner = r.owner();
    let doc = r#"{"slug":"night-run","title":"Nocturne night run release"}"#;
    let (code, _, t) = r
        .call("POST", "/p/waivers/api/docs", Some(&owner), true, Some(doc))
        .await;
    assert_eq!(code, 200, "{t}");
    let id = parse(&t)["id"].as_str().unwrap().to_string();
    let draft = r#"{"body_md":"Nocturne runs are after dark.\n\n[initials] Staff may stop a run.","valid_days":365}"#;
    let url = format!("/p/waivers/api/admin/docs/{id}/versions");
    let (code, _, t) = r.call("POST", &url, Some(&owner), true, Some(draft)).await;
    assert_eq!((code, parse(&t)["n"].as_i64()), (200, Some(1)), "{t}");
    let publ = format!("{url}/1/publish");
    let (code, _, t) = r.call("POST", &publ, Some(&owner), true, Some("{}")).await;
    assert_eq!((code, parse(&t)["error"].as_str()), (403, Some("step_up")));
    let up = r.step_up(&owner);
    let (code, _, t) = r.call("POST", &publ, Some(&up), true, Some("{}")).await;
    assert_eq!(code, 200, "{t}");
    // A member signs for themself, drawn on the pad, initialling the key clause.
    let member = r.editor(&owner);
    let me = member.user.to_string();
    let (code, _, t) = r
        .call(
            "GET",
            "/p/waivers/api/docs/night-run",
            Some(&member),
            false,
            None,
        )
        .await;
    assert_eq!(code, 200, "{t}");
    assert_eq!(parse(&t)["dependents"][0]["id"].as_str(), Some(me.as_str()));
    let sign = format!(
        r#"{{"n":1,"dependent":"{me}","typed_name":"Ada Nocturne","sig_path":"M12 30l3 1 4 0","initials":{{"c2":"AN"}}}}"#
    );
    let (code, _, t) = r
        .call(
            "POST",
            "/p/waivers/api/docs/night-run/sign",
            Some(&member),
            false,
            Some(&sign),
        )
        .await;
    assert_eq!(code, 403, "CSRF still guards the sign route: {t}");
    let (code, _, t) = r
        .call(
            "POST",
            "/p/waivers/api/docs/night-run/sign",
            Some(&member),
            true,
            Some(&sign),
        )
        .await;
    assert_eq!(code, 200, "{t}");
    let sig = parse(&t)["id"].as_str().unwrap().to_string();
    let other = format!(
        r#"{{"n":1,"dependent":"{}","typed_name":"X","sig_path":"","initials":{{"c2":"X"}}}}"#,
        owner.user
    );
    let (code, _, _) = r
        .call(
            "POST",
            "/p/waivers/api/docs/night-run/sign",
            Some(&member),
            true,
            Some(&other),
        )
        .await;
    assert_eq!(code, 403, "not a guardian of someone else");
    let pdf = format!("/p/waivers/api/admin/signatures/{sig}/pdf");
    let (code, res, _) = r.call("GET", &pdf, Some(&owner), false, None).await;
    assert_eq!(code, 200);
    assert_eq!(res.headers()["content-type"], "application/pdf");
    let stored = walk(r.dir.path()).into_iter().filter(|p| {
        p.components().any(|c| c.as_os_str() == "waivers")
            && std::fs::read(p).is_ok_and(|b| b.starts_with(b"%PDF"))
    });
    assert_eq!(
        stored.count(),
        1,
        "one signed copy in the private waivers dir"
    );
}

#[cfg(feature = "waivers")]
fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}
