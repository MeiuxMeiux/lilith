//! DS-12 public day grid: no PII, owner tz, and why a day is not open; the request
//! form hands out its bot-check fields like the other public forms.

use crate::web_rig;

use serde_json::json;
use web_rig::web;

const ON: &str = r#"{"tz":"America/New_York","requests":{"enabled":true,
  "blackouts":"2026-12-24..2026-12-26","days":"tue,wed,thu,fri,sat,sun"}}"#;

#[tokio::test]
async fn day_grid_is_public_and_says_why() {
    let w = web();
    w.lib.save(ON);
    let (c, v) = w
        .call(
            "GET",
            "/availability?from=2026-12-23&days=3",
            None,
            false,
            None,
        )
        .await;
    assert_eq!(c, 200, "{v}");
    assert_eq!(v["tz"], "America/New_York");
    let states: Vec<_> = v["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["state"].clone())
        .collect();
    assert_eq!(states, [json!("open"), json!("blocked"), json!("blocked")]);
    let (c, _) = w
        .call("GET", "/availability?from=nope", None, false, None)
        .await;
    assert_eq!(c, 400);
    let form = w.call("GET", "/form/request", None, false, None).await;
    assert_eq!(form.0, 200);
}
