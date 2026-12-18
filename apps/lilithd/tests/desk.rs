//! W4-09b: the desk plugin mounts at /p/desk behind the kernel gate. Enabled, an owner
//! pitches and reads a story (session, CSRF, live `desk.*`); an illegal move is refused
//! over HTTP; every move is logged and audited together; disabled, the routes are inert
//! 404s and no row is touched; re-enabled, the same story is back.
#![cfg(feature = "desk")]

use crate::rig;

use rig::{parse, rig, Rig};
use serde_json::json;

fn rows(r: &Rig) -> [i64; 3] {
    let st = &r.booted.state.store;
    let n = |t: &str| {
        let q = format!("SELECT COUNT(*) FROM {t}");
        st.read(|c| Ok(c.one::<(i64,)>(&q, [])?.0)).unwrap()
    };
    [n("desk_stories"), n("desk_transitions"), n("audit_log")]
}

fn set(r: &Rig, id: &str, on: bool) {
    let p = &r.booted.state.plugins;
    match on {
        true => p.enable(id).unwrap(),
        false => p.disable(id).unwrap(),
    }
}

#[tokio::test]
async fn desk_serves_refuses_illegal_and_disable_is_inert() {
    let r = rig();
    let owner = r.owner();
    let list = "/p/desk/stories?state=pitch";
    assert_eq!(r.call("GET", list, None, false, None).await.0, 404);
    set(&r, "content", true);
    set(&r, "desk", true);

    let pitch = json!({ "kind": "news", "headline": "Nocturne opens late" }).to_string();
    let post = |w, csrf| r.call("POST", "/p/desk/stories", w, csrf, Some(&pitch));
    assert_eq!(post(None, false).await.0, 401, "no session");
    assert_eq!(post(Some(&owner), false).await.0, 403, "no CSRF");
    let before = rows(&r);
    let (code, _, text) = post(Some(&owner), true).await;
    assert_eq!(code, 200, "{text}");
    let story = parse(&text);
    let id = story["id"].as_str().unwrap().to_string();
    assert_eq!(story["state"], json!("pitch"));
    let after = rows(&r);
    assert_eq!(after[0], before[0] + 1);
    assert!(
        after[1] > before[1] && after[2] > before[2],
        "logged + audited"
    );

    let url = format!("/p/desk/stories/{id}");
    assert_eq!(r.call("GET", &url, None, false, None).await.0, 401);
    let (code, _, text) = r.call("GET", &url, Some(&owner), false, None).await;
    assert_eq!(
        (code, parse(&text)["headline"].clone()),
        (200, json!("Nocturne opens late"))
    );

    let illegal = format!("{url}/act/publish");
    let held = rows(&r);
    let (code, _, text) = r.call("POST", &illegal, Some(&owner), true, None).await;
    assert_eq!(code, 409, "pitch -> publish is not in TRANSITIONS: {text}");
    assert_eq!(rows(&r), held, "a refused move writes nothing");
    let accept = format!("{url}/act/accept");
    let (code, _, text) = r.call("POST", &accept, Some(&owner), true, None).await;
    assert_eq!(
        (code, parse(&text)["state"].clone()),
        (200, json!("accepted")),
        "{text}"
    );
    let before = rows(&r);

    set(&r, "desk", false);
    assert_eq!(r.call("GET", &url, Some(&owner), false, None).await.0, 404);
    assert_eq!(post(Some(&owner), true).await.0, 404, "inert");
    assert_eq!(rows(&r), before, "disable never deletes");

    set(&r, "desk", true);
    let (code, _, text) = r.call("GET", &url, Some(&owner), false, None).await;
    assert_eq!(code, 200);
    let v = parse(&text);
    assert_eq!(
        (v["id"].clone(), v["state"].clone()),
        (json!(id), json!("accepted"))
    );
    assert_eq!(rows(&r), before, "same data");
}
