use super::*;
use serde_json::json;

const HOME: &str = include_str!("../../../../../tools/lighthouse/fixture-home.json");

fn rec() -> Value {
    serde_json::from_str(HOME).expect("recorded fixture is JSON")
}

#[test]
fn parses_recorded_mobile_report() {
    let r = rec();
    assert_eq!(r["configSettings"]["formFactor"], "mobile");
    assert_eq!(scores(&r).unwrap(), [100, 100, 100, 100]);
}

#[test]
fn missing_category_is_an_error() {
    let mut r = rec();
    r["categories"]["seo"]["score"] = Value::Null;
    assert_eq!(scores(&r).unwrap_err(), "no seo score");
}

#[test]
fn floor_and_ratchet() {
    let s = scores(&rec()).unwrap();
    assert!(judge(s, 95, None).is_empty());
    let stored = json!({"performance": 100, "seo": 100});
    assert!(judge(s, 95, Some(&stored)).is_empty());
    let low = [94, 100, 99, 100];
    assert_eq!(judge(low, 95, None), vec!["performance 94 < floor 95"]);
    let bad = judge(low, 95, Some(&stored));
    assert_eq!(
        bad,
        vec!["performance 94 < floor 95", "performance 94 < ratchet 100"]
    );
    let c = check_page(
        "/",
        [99, 100, 98, 100],
        95,
        Some(&json!({"best-practices": 100})),
    );
    assert_eq!(c.status, "fail");
    assert!(c.detail.contains("best-practices 98 < ratchet 100"));
    assert_eq!(check_page("/", s, 95, Some(&stored)).status, "pass");
}

#[test]
fn checked_in_ratchet_holds_the_floor() {
    let t = include_str!("../../../../../docs/budgets/lighthouse.json");
    let m: Map<String, Value> = serde_json::from_str(t).unwrap();
    for p in ["/", "/features", "/waitlist"] {
        for c in CATS {
            assert!(m[p][c].as_u64().unwrap() >= 95, "{p} {c}");
        }
    }
}

#[test]
fn tidy_removes_only_ours() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("lh");
    std::fs::create_dir_all(root.join("org.chromium.Chromium.x/Crashpad")).unwrap();
    std::fs::write(root.join("report.json"), "{}").unwrap();
    std::fs::write(root.join("org.chromium.Chromium.x/SingletonCookie"), "").unwrap();
    std::fs::write(root.join("org.chromium.Chromium.x/Crashpad/a.dmp"), "").unwrap();
    std::fs::create_dir_all(root.join("lilith-lh-profile/Default/Cache")).unwrap();
    std::fs::write(root.join("lilith-lh-profile/Default/Cache/data_0"), "").unwrap();
    std::fs::write(root.join("lilith-lh-profile/chrome.pid"), "").unwrap();
    std::fs::write(root.join("keep.txt"), "x").unwrap();
    let kept = super::lighthouse_run::tidy(&root);
    assert_eq!(kept, vec![root.join("keep.txt")]);
    assert!(!root.join("org.chromium.Chromium.x").exists());
    assert!(!root.join("lilith-lh-profile").exists());
}
