//! W7-02 over the routes: an entity, a $0 lexicon pass whose rerun is all cache hits, a
//! person's label outranking the model's, the entity page (JSON and no-JS HTML, every
//! number a link to its rows) and the CSV dump with its query and row count.
#![cfg(feature = "dantalion")]

use crate::rig;

use std::sync::Arc;

use axum::body::Body;
use axum::http::Request;
use lilith_plugin_dantalion::{Archive, Staging};
use lilith_store::PluginStore;
use rig::{parse, rig};
use serde_json::json;

#[tokio::test]
async fn labels_aggregate_and_dump_over_the_routes() {
    let r = rig();
    let owner = r.owner();
    r.booted.state.plugins.enable("dantalion").unwrap();
    let h = PluginStore::new(r.booted.state.store.clone(), "dantalion_").unwrap();
    let st = Staging(Archive::new(h, Arc::new(lilithd::wire::now_ms)));
    let item = |id: &str, body: &str, t: i64| {
        json!({"id": id, "kind": "post", "community": "nocturne",
        "title": "Lantern", "body": body, "author": "LanternKeeper", "created": t})
    };
    let body = json!({"items": [item("p1", "the lantern is great", 1_700_000_500),
        item("p2", "lantern broken, avoid", 1_700_000_400)]});
    let staged = st.ingest("test", &body.to_string()).unwrap().staged;
    assert_eq!(st.promote(&staged, "test").unwrap(), 2);

    let ent = r#"{"name": "lantern", "terms": "lantern"}"#;
    assert_eq!(
        r.call(
            "POST",
            "/p/dantalion/entities",
            Some(&owner),
            false,
            Some(ent)
        )
        .await
        .0,
        403,
        "no csrf"
    );
    assert_eq!(
        r.call(
            "POST",
            "/p/dantalion/entities",
            Some(&owner),
            true,
            Some(ent)
        )
        .await
        .0,
        200
    );
    let (code, _, text) = r
        .call(
            "POST",
            "/p/dantalion/e/lantern/pass",
            Some(&owner),
            true,
            Some("{}"),
        )
        .await;
    assert_eq!(code, 200, "{text}");
    assert_eq!(parse(&text)["labelled"], 2);
    let again = r
        .call(
            "POST",
            "/p/dantalion/e/lantern/pass",
            Some(&owner),
            true,
            Some("{}"),
        )
        .await
        .2;
    assert_eq!(parse(&again)["cached"], 2, "rerun costs nothing");

    let label = r#"{"item": "p2", "entity": "lantern", "label": "pos"}"#;
    assert_eq!(
        r.call(
            "POST",
            "/p/dantalion/labels",
            Some(&owner),
            true,
            Some(label)
        )
        .await
        .0,
        200
    );
    let (_, _, text) = r
        .call("GET", "/p/dantalion/e/lantern", Some(&owner), false, None)
        .await;
    let v = parse(&text);
    assert_eq!(
        (
            v["buckets"][0]["pos"].clone(),
            v["buckets"][0]["human"].clone()
        ),
        (2.into(), 1.into())
    );
    assert_eq!(v["buckets"][0]["small"], true);

    let (code, res, csv) = r
        .call(
            "GET",
            "/p/dantalion/e/lantern/report.csv",
            Some(&owner),
            false,
            None,
        )
        .await;
    assert_eq!(code, 200);
    assert!(res.headers()["content-type"]
        .to_str()
        .unwrap()
        .starts_with("text/csv"));
    assert!(
        csv.starts_with("# query: entity=lantern") && csv.contains("# rows: 1 buckets, 2 items")
    );

    let req = Request::get("/p/dantalion/e/lantern")
        .header("cookie", owner.cookie())
        .header("accept", "text/html")
        .body(Body::empty())
        .unwrap();
    let (code, _, page) = r.send(req).await;
    assert_eq!(code, 200);
    assert!(page.contains("<table>") && page.contains("label=pos") && !page.contains("<script"));
}
