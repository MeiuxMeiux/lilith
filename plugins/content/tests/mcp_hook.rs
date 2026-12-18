//! W7-04e: `pages.set_status` hands the host's publish observer the ids that went live,
//! once per committed publish, after the transaction; never on a dry run, a refusal,
//! a draft move, a schedule or a blocks save.

mod mcp_rig;

use std::sync::{Arc, Mutex};

use lilith_mcp::Scope;
use lilith_plugin_content::tree::Observer;
use mcp_rig as rig;
use rig::ask::{call, refusal};
use serde_json::json;

type Seen = Arc<Mutex<Vec<Vec<String>>>>;

fn observer() -> (Observer, Seen) {
    let seen: Seen = Arc::default();
    let s = seen.clone();
    let o: Observer = Arc::new(move |ids: &[String]| s.lock().unwrap().push(ids.to_vec()));
    (o, seen)
}

fn status(id: &str, to: &str) -> serde_json::Value {
    json!({"id": id, "to": to})
}

#[test]
fn publish_fires_once_with_the_id_after_commit() {
    let r = rig::rig();
    let id = r.page("about").id;
    let (o, seen) = observer();
    let m = r.mint(&[Scope::ContentPublish, Scope::ContentEdit]);
    let s = r.server_obs(&m, Some(o));
    let got = call(&s, "pages.set_status", status(&id, "published"));
    assert_eq!(got["result"]["status"], "published", "{got}");
    assert_eq!(*seen.lock().unwrap(), vec![vec![id.clone()]]);
    let back = call(&s, "pages.set_status", status(&id, "draft"));
    assert_eq!(back["result"]["status"], "draft", "{back}");
    assert_eq!(
        seen.lock().unwrap().len(),
        1,
        "a draft move is not a publish"
    );
}

#[test]
fn dry_run_refusal_schedule_and_saves_stay_silent() {
    let r = rig::rig();
    let id = r.page("about").id;
    let (o, seen) = observer();
    let m = r.mint(&[Scope::ContentPublish, Scope::ContentEdit]);
    let s = r.server_obs(&m, Some(o));
    let mut dry = status(&id, "published");
    dry["dry_run"] = json!(true);
    let d = call(&s, "pages.set_status", dry);
    assert_eq!(
        (d["ok"].clone(), d["dry_run"].clone()),
        (json!(true), json!(true))
    );
    let gone = call(
        &s,
        "pages.set_status",
        status("nocturne-missing", "published"),
    );
    assert_eq!(refusal(&gone)["error"], "unknown_page");
    let at = rig::T0 + 60_000;
    let sch = call(
        &s,
        "pages.set_status",
        json!({"id": id, "to": "scheduled", "at_ms": at}),
    );
    assert_eq!(sch["result"]["status"], "scheduled", "{sch}");
    let blocks = json!([{"kind": "heading", "level": 2, "text": "Dusk"}]);
    let save = call(
        &s,
        "pages.save_blocks",
        json!({"id": id, "base_rev": 0, "blocks": blocks}),
    );
    assert_eq!(save["result"]["rev"], 1, "{save}");
    assert!(
        seen.lock().unwrap().is_empty(),
        "{:?}",
        seen.lock().unwrap()
    );
}

#[test]
fn without_an_observer_publish_still_works() {
    let r = rig::rig();
    let id = r.page("about").id;
    let s = r.server(&[Scope::ContentPublish]);
    let got = call(&s, "pages.set_status", status(&id, "published"));
    assert_eq!(got["result"]["status"], "published", "{got}");
}
