//! DS-58: `lilith export support --data <dir> --json` on a Nocturne fixture DB. The output
//! holds tickets/roadmap/changelog with times and counts only: no `@`, no IPv4, no reporter,
//! member, body, internal note, user agent, page URL or shot key; the DB bytes never change.

mod export_fixture;

use export_fixture::{export, has_ipv4, product};

#[test]
fn export_has_the_shape_and_no_personal_data() {
    let (tmp, db) = product(true);
    let before = std::fs::read(&db).expect("read");
    let (code, v) = export(tmp.path(), &[]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["schema"], "lilith.cli/export-support@1");
    let d = &v["data"];
    assert_eq!(d["schema"], 1);
    let text = d.to_string();
    assert!(!text.contains('@'), "an @ leaked: {text}");
    assert!(!has_ipv4(&text), "an IPv4 leaked: {text}");
    for bad in [
        "nocturne-fan",
        "anonhash",
        "nocturne-member",
        "nocturne-staff",
        "secret internal",
        "still broken",
        "Mozilla",
        "https://",
        "shotkey",
        "reporter",
        "member_id",
        "selector",
    ] {
        assert!(!text.contains(bad), "{bad} leaked: {text}");
    }
    assert_eq!(
        std::fs::read(&db).expect("read"),
        before,
        "export changed the db"
    );

    let t = d["tickets"].as_array().expect("tickets");
    let ids: Vec<&str> = t.iter().map(|x| x["id"].as_str().unwrap_or("")).collect();
    assert_eq!(ids, ["t1", "t2", "t4"], "hidden t3 must stay out");
    let t1 = &t[0];
    assert_eq!(
        (t1["kind"].as_str(), t1["status"].as_str()),
        (Some("bug"), Some("resolved"))
    );
    assert_eq!(t1["title"], "Player stalls on track 3");
    assert_eq!(t1["created"], 1_780_000_000_000_i64);
    assert_eq!(
        t1["first_staff_reply"], 1_780_000_500_000_i64,
        "own + internal comments skip"
    );
    assert_eq!(t1["closed"], 1_780_000_700_000_i64);
    assert_eq!(t1["has_pin"], true);
    let t2 = &t[1];
    assert_eq!(t2["title"], "Reach me at [redacted] or [redacted]");
    assert!(t2["first_staff_reply"].is_null() && t2["closed"].is_null());
    assert_eq!(t2["has_pin"], false);

    let r = d["roadmap"].as_array().expect("roadmap");
    assert_eq!(r.len(), 2);
    assert_eq!(
        (r[0]["id"].as_str(), r[0]["votes"].as_i64()),
        (Some("i1"), Some(2))
    );
    assert_eq!(
        (r[0]["status"].as_str(), r[0]["source"].as_str()),
        (Some("next"), Some("request"))
    );
    assert_eq!(r[1]["votes"], 0);

    let c = d["changelog"].as_array().expect("changelog");
    let got: Vec<(&str, &str)> = c
        .iter()
        .map(|e| {
            (
                e["title"].as_str().unwrap_or(""),
                e["body"].as_str().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            ("Faster player", "Loads in half the time"),
            ("Edited text", "")
        ]
    );
    assert_eq!(
        (c[0]["version"].as_str(), c[0]["date"].as_str()),
        (Some("1.2.0"), Some("2026-05-28"))
    );
    assert_eq!(
        d["plugins"],
        serde_json::json!({"tickets": true, "roadmap": true, "changelog": true})
    );
}

#[test]
fn since_filters_and_bad_input_is_usage() {
    let (tmp, _db) = product(true);
    let (code, v) = export(tmp.path(), &["--since", "2026-01-01"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["data"]["since"], 1_767_225_600_000_i64);
    let ids: Vec<&str> = v["data"]["tickets"]
        .as_array()
        .expect("t")
        .iter()
        .map(|x| x["id"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(ids, ["t1", "t2"]);
    let (code, v) = export(tmp.path(), &["--since", "2026-12-07T13:29:05Z"]);
    assert_eq!(
        (code, v["data"]["since"].as_i64()),
        (0, Some(1_796_650_145_000))
    );
    assert_eq!(v["data"]["tickets"].as_array().map(Vec::len), Some(0));
    let (code, v) = export(tmp.path(), &["--since", "yesterday"]);
    assert_eq!((code, v["error"]["code"].as_str()), (2, Some("usage")));
    let empty = tempfile::tempdir().expect("tempdir");
    let (code, _) = export(empty.path(), &[]);
    assert_eq!(code, 2, "no database = usage, never created");
    assert!(!empty.path().join("db").exists());
}

#[test]
fn a_site_without_roadmap_exports_an_empty_list() {
    let (tmp, _db) = product(false);
    let (code, v) = export(tmp.path(), &[]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["data"]["plugins"]["roadmap"], false);
    assert_eq!(v["data"]["roadmap"], serde_json::json!([]));
    assert_eq!(v["data"]["tickets"].as_array().map(Vec::len), Some(3));
}
