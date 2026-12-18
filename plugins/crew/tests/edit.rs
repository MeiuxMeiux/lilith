//! BURN-DOUBLE-A2-07: edit, archive/restore and rules over `/p/crew/api/*`. Archiving
//! lowers a run's cap without cancelling a seat, an archived member can't be assigned,
//! bad rules are refused whole, and every write answers 401/403 before touching anything.

use serde_json::{json, Value};

#[path = "web_rig/mod.rs"]
mod web_rig;
use web_rig::App;

fn writes(m: &str) -> Vec<(&'static str, String, Value)> {
    vec![
        (
            "POST",
            format!("/api/members/{m}"),
            json!({"name": "Nocturne Zed", "tier": "junior"}),
        ),
        ("POST", format!("/api/members/{m}/archive"), Value::Null),
        ("POST", format!("/api/members/{m}/restore"), Value::Null),
        ("PUT", "/api/rules".into(), json!({"ratio": 1})),
    ]
}

#[tokio::test]
async fn writes_deny_stranger_401_and_viewer_403_and_change_nothing() {
    let a = App::new();
    let m = a.1.adult("Ada", "2027-06-01");
    let (before, rules) = (a.1.r.view().unwrap(), a.1.r.rules().unwrap());
    for (method, path, body) in writes(&m) {
        let (c, _) = a.call(method, &path, None, body.clone()).await;
        assert_eq!(c, 401, "{method} {path}");
        let (c, v) = a.call(method, &path, Some("eye"), body.clone()).await;
        assert_eq!(
            (c, &v["error"]),
            (403, &json!("forbidden")),
            "{method} {path}"
        );
    }
    assert_eq!(a.1.r.view().unwrap().members, before.members);
    assert_eq!(a.1.r.rules().unwrap(), rules);
    assert_eq!(
        a.call("GET", "/api/rules", Some("eye"), Value::Null)
            .await
            .0,
        200
    );
}

#[tokio::test]
async fn edit_changes_name_phone_tier_and_keeps_history() {
    let a = App::new();
    let m = a.1.adult("Ada", "2027-06-01");
    let body = json!({"name": " Ada Lovel ", "tier": "junior", "phone": "555-0100"});
    let (c, v) = a
        .call("POST", &format!("/api/members/{m}"), Some("boss"), body)
        .await;
    assert_eq!(c, 200, "{v}");
    assert_eq!(
        (&v["name"], &v["tier"], &v["phone"]),
        (&json!("Ada Lovel"), &json!("junior"), &json!("555-0100"))
    );
    let bad = json!({"name": "", "tier": "adult"});
    assert_eq!(
        a.call("POST", &format!("/api/members/{m}"), Some("boss"), bad)
            .await
            .0,
        422
    );
    let nope = json!({"name": "X", "tier": "adult"});
    assert_eq!(
        a.call("POST", "/api/members/nope", Some("boss"), nope)
            .await
            .0,
        404
    );
    let log: Vec<(String, String)> = a.1.r_log("SELECT action, name FROM crew_member_log");
    assert_eq!(log, vec![("edit".into(), "Ada".into())]);
}

#[tokio::test]
async fn archive_lowers_cap_flags_seats_and_never_cancels_then_restore() {
    let a = App::new();
    a.1.run("sun", "2026-12-13", None, 16);
    let (x, y) = (
        a.1.adult("Ada", "2027-06-01"),
        a.1.adult("Bea", "2027-06-01"),
    );
    a.1.r.assign("sun", &x, "lead").unwrap();
    a.1.r.assign("sun", &y, "crew").unwrap();
    assert_eq!(a.1.r.cap("sun"), Some(16));
    let (c, v) = a
        .call(
            "POST",
            &format!("/api/members/{y}/archive"),
            Some("boss"),
            Value::Null,
        )
        .await;
    assert_eq!(c, 200, "{v}");
    assert_eq!(v["member"]["archived"], json!(true));
    assert_eq!(
        v["trips"][0]["id"],
        json!("sun"),
        "warns: still on a future trip"
    );
    assert_eq!(
        (&v["trips"][0]["cap"], &v["trips"][0]["overbooked"]),
        (&json!(0), &json!(16))
    );
    assert_eq!(a.1.r.cap("sun"), Some(0), "archived is not counted");
    assert_eq!(
        a.1.r.crew("sun").unwrap().len(),
        2,
        "no row removed, no seat cancelled"
    );
    let e = a.1.r.assign("sun", &y, "crew").unwrap_err();
    assert_eq!(e.word(), "not_assignable");
    assert!(a.1.r.ready().is_err());
    let (c, v) = a
        .call(
            "POST",
            &format!("/api/members/{y}/restore"),
            Some("boss"),
            Value::Null,
        )
        .await;
    assert_eq!((c, &v["member"]["archived"]), (200, &json!(false)));
    assert_eq!(a.1.r.cap("sun"), Some(16));
    let log: Vec<(String, String)> =
        a.1.r_log("SELECT action, by FROM crew_member_log ORDER BY rowid");
    assert_eq!(
        log,
        vec![
            ("archive".into(), "boss".into()),
            ("restore".into(), "boss".into())
        ]
    );
}
