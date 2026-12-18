//! W5-07b admin inquiry list: newest first, paged by cursor, filtered by status, bad
//! queries 400.

use crate::web_rig;

use serde_json::json;
use web_rig::{web, ADMIN};

#[tokio::test]
async fn list_pages_and_filters() {
    let w = web();
    let mut ids = Vec::new();
    for _ in 0..3 {
        ids.push(w.lib.inquiry().to_string());
        w.lib.advance(1000);
    }
    w.lib
        .intake
        .act(
            ids[0].parse().unwrap(),
            lilith_plugin_intake::Action::MarkSpam,
        )
        .unwrap();
    let (code, p1) = w
        .call("GET", "/admin/inquiries?limit=2", Some(ADMIN), false, None)
        .await;
    assert_eq!(code, 200);
    let got: Vec<_> = p1["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].clone())
        .collect();
    assert_eq!(got, [json!(ids[2]), json!(ids[1])], "newest first");
    assert_eq!(p1["items"][0]["flagged"], json!(false));
    let next = p1["next"].as_str().unwrap();
    let (_, p2) = w
        .call(
            "GET",
            &format!("/admin/inquiries?limit=2&before={next}"),
            Some(ADMIN),
            false,
            None,
        )
        .await;
    assert_eq!(p2["items"][0]["id"], json!(ids[0]));
    assert_eq!(p2["next"], json!(null));
    let (_, spam) = w
        .call(
            "GET",
            "/admin/inquiries?status=spam",
            Some(ADMIN),
            false,
            None,
        )
        .await;
    assert_eq!(spam["items"].as_array().unwrap().len(), 1);
    for bad in ["?status=lost", "?limit=0", "?limit=101", "?before=x"] {
        let code = w
            .call(
                "GET",
                &format!("/admin/inquiries{bad}"),
                Some(ADMIN),
                false,
                None,
            )
            .await
            .0;
        assert_eq!(code, 400, "{bad}");
    }
}
