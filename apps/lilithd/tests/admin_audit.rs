//! BURN A2-06: GET /admin/api/audit, the read-only activity log. roles.manage only;
//! names, plain words, allowlisted details (a planted secret never leaves); stable paging.

use crate::rig;

use lilith_auth::rbac;
use lilithd::audit::{append_on, ChainHook};
use rig::{parse, rig, Rig, Who};
use serde_json::Value;

const A: &str = "/admin/api/audit";

async fn get(r: &Rig, w: Option<&Who>, q: &str) -> (u16, String) {
    let (code, _, body) = r.call("GET", &format!("{A}{q}"), w, false, None).await;
    (code, body)
}

fn plant(r: &Rig, actor: &str, action: &str, target: &str, data: &str) {
    let w = r
        .booted
        .state
        .store
        .write(|c| append_on(c, actor, action, target, data));
    w.unwrap();
}

fn member(r: &Rig, o: &Who, name: &str, role: &str) -> Who {
    let st = &r.booted.state.store;
    let u = rbac::in_tx(st, |c| rbac::create_user(c, &ChainHook, o.user, name, role)).unwrap();
    r.who(u)
}

fn row<'a>(rows: &'a [Value], action: &str) -> &'a Value {
    rows.iter().find(|x| x["action"] == action).expect(action)
}

#[tokio::test]
async fn stranger_401_member_and_editor_403() {
    let r = rig();
    let o = r.owner();
    assert_eq!(get(&r, None, "").await.0, 401);
    let m = member(&r, &o, "Nocturne Member", "member");
    assert_eq!(get(&r, Some(&m), "").await.0, 403);
    let (code, body) = get(&r, Some(&r.editor(&o)), "").await;
    assert!(code == 403 && !body.contains("rbac"), "{code} {body}");
}

#[tokio::test]
async fn who_changed_a_role_with_names_and_no_secret() {
    let r = rig();
    let o = r.owner();
    let e = r.editor(&o);
    let st = &r.booted.state.store;
    rbac::in_tx(st, |c| {
        rbac::set_role(c, &ChainHook, o.user, e.user, "admin")
    })
    .unwrap();
    let me = o.user.to_string();
    plant(
        &r,
        &me,
        "waivers.publish",
        "trip-waiver",
        r#"{"version":3,"note":"PLANTED-SECRET"}"#,
    );
    plant(
        &r,
        &me,
        "intake.note",
        "has PLANTED-SECRET spaces",
        r#"{"body":"PLANTED-SECRET"}"#,
    );

    let (code, body) = get(&r, Some(&o), "").await;
    assert_eq!(code, 200, "{body}");
    assert!(!body.contains("PLANTED-SECRET"), "{body}");
    let v = parse(&body);
    let rows = v["rows"].as_array().unwrap();
    let pubd = row(rows, "waivers.publish");
    assert_eq!(pubd["words"], "published a waiver");
    assert_eq!(
        (pubd["name"].as_str(), pubd["detail"]["version"].as_i64()),
        (Some("Nocturne Owner"), Some(3))
    );
    let rc = row(rows, "rbac.RoleChanged");
    assert_eq!(rc["who"], me.as_str(), "the acting user, not the hook");
    assert_eq!(rc["name"], "Nocturne Owner");
    assert_eq!(
        (rc["detail"]["from"].as_str(), rc["detail"]["to"].as_str()),
        (Some("editor"), Some("admin"))
    );
    assert_eq!(rc["words"], "changed someone's role");
    assert_eq!(v["chain"]["intact"], true);
    let people = v["people"].as_array().unwrap();
    assert!(people.iter().any(|p| p["name"] == "Nocturne Editor"));

    let (_, only) = get(&r, Some(&o), "?action=waivers.").await;
    let only = parse(&only);
    assert!(only["rows"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x["action"] == "waivers.publish"));
    let (_, nobody) = get(&r, Some(&o), &format!("?person={}", e.user)).await;
    assert!(
        parse(&nobody)["rows"].as_array().unwrap().is_empty(),
        "the editor acted on nothing"
    );
}

#[tokio::test]
async fn paging_is_stable_while_rows_are_added() {
    let r = rig();
    let o = r.owner();
    let me = o.user.to_string();
    for i in 0..120 {
        plant(&r, &me, "test.step", &format!("t{i}"), "{}");
    }
    let seqs = |v: &Value| -> Vec<i64> {
        v["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["seq"].as_i64().unwrap())
            .collect()
    };
    let p1 = parse(&get(&r, Some(&o), "?action=test.").await.1);
    assert_eq!(seqs(&p1).len(), 50);
    let next = p1["next"].as_i64().expect("a next cursor");
    let q2 = format!("?action=test.&before={next}");
    let p2 = parse(&get(&r, Some(&o), &q2).await.1);
    for i in 0..5 {
        plant(&r, &me, "test.step", &format!("late{i}"), "{}");
    }
    let again = parse(&get(&r, Some(&o), &q2).await.1);
    assert_eq!(seqs(&p2), seqs(&again), "new rows never shift a page");
    let (a, b) = (seqs(&p1), seqs(&p2));
    assert!(
        a.iter().all(|s| !b.contains(s)) && a.last() > b.first(),
        "no overlap, newest first"
    );
    let q3 = format!("?action=test.&before={}", p2["next"].as_i64().unwrap());
    let p3 = parse(&get(&r, Some(&o), &q3).await.1);
    assert_eq!((seqs(&p3).len(), p3["next"].is_null()), (20, true));
}
