//! W1-29: /admin/api/account devices, sessions and recovery over lilith-auth, as the
//! account panel calls them: lists hold no secrets, writes need CSRF, step-up gates
//! remove/link/add/recovery, and another user's session cannot be revoked.

use crate::rig;

use rig::{parse, rig};

const A: &str = "/admin/api/account";

#[tokio::test]
async fn devices_sessions_and_recovery() {
    let r = rig();
    let o = r.owner();
    let (code, _, body) = r
        .call("GET", &format!("{A}/devices"), Some(&o), false, None)
        .await;
    assert_eq!(
        (code, parse(&body)["devices"].as_array().map(Vec::len)),
        (200, Some(0))
    );
    let (code, _, body) = r
        .call("GET", &format!("{A}/sessions"), Some(&o), false, None)
        .await;
    assert_eq!(code, 200);
    let rows = parse(&body)["sessions"].as_array().unwrap().clone();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["current"], true);
    assert!(
        !body.contains(&o.issued.token),
        "no token material in the list"
    );

    // CSRF on writes; step-up on recovery, link and add
    let no_csrf = r
        .call(
            "POST",
            &format!("{A}/recovery"),
            Some(&o),
            false,
            Some("{}"),
        )
        .await;
    assert_eq!(no_csrf.0, 403);
    for p in ["recovery", "devices/link", "devices/add/begin"] {
        let (code, res, _) = r
            .call("POST", &format!("{A}/{p}"), Some(&o), true, Some("{}"))
            .await;
        assert_eq!(code, 401, "{p}");
        assert!(
            res.headers().get("www-authenticate").is_some(),
            "{p}: step-up hint"
        );
    }
    let up = r.step_up(&o);
    let (code, _, body) = r
        .call(
            "POST",
            &format!("{A}/recovery"),
            Some(&up),
            true,
            Some("{}"),
        )
        .await;
    assert_eq!(code, 200);
    assert!(!parse(&body)["codes"].as_array().unwrap().is_empty());
    let (code, _, body) = r
        .call(
            "POST",
            &format!("{A}/devices/link"),
            Some(&up),
            true,
            Some("{}"),
        )
        .await;
    assert_eq!(code, 200);
    let link = parse(&body)["link"].as_str().unwrap().to_string();
    let token = link
        .strip_prefix("http://localhost:8787/admin/add-device#")
        .unwrap();
    assert_eq!(token.len(), 64, "token shown once, in the fragment");
    let (code, _, body) = r
        .call(
            "POST",
            &format!("{A}/devices/add/begin"),
            Some(&up),
            true,
            Some("{}"),
        )
        .await;
    assert_eq!(code, 200);
    let v = parse(&body);
    assert!(v["ceremony"].is_string() && v["options"].is_object());

    // unknown devices answer with the panel's reason code
    let lbl = Some("{\"label\":\"Laptop\"}");
    let (code, _, body) = r
        .call(
            "PUT",
            &format!("{A}/devices/nocturne"),
            Some(&up),
            true,
            lbl,
        )
        .await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (404, Some("unknown_device"))
    );
    let (code, _, _) = r
        .call(
            "DELETE",
            &format!("{A}/devices/nocturne"),
            Some(&up),
            true,
            None,
        )
        .await;
    assert_eq!(code, 404);

    // an editor cannot revoke the owner's session; the owner can end their own
    let (_, _, body) = r
        .call("GET", &format!("{A}/sessions"), Some(&up), false, None)
        .await;
    let sid = parse(&body)["sessions"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let e = r.editor(&up);
    let url = format!("{A}/sessions/{sid}");
    assert_eq!(r.call("DELETE", &url, Some(&e), true, None).await.0, 403);
    assert_eq!(r.call("DELETE", &url, Some(&up), true, None).await.0, 200);
    let (code, _, _) = r
        .call("GET", &format!("{A}/sessions"), Some(&up), false, None)
        .await;
    assert_eq!(code, 401, "revoked session is signed out at once");
}
