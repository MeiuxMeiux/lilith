//! W3-07b: a DIY seed set saved as the default is derived for both modes; the sheet the
//! site serves meets AA on every checker pair in dark, light and auto, and the derive
//! preview lists its nudges.
#![cfg(feature = "content")]

use crate::rig;

use std::collections::BTreeMap;

use lilith_skin::{parse_hex, ratio, PAIRS};
use rig::{parse, rig};

/// `--li-*` colour values of the rule starting at `sel` (first match after `from`).
fn block(css: &str, sel: &str) -> BTreeMap<String, [u8; 3]> {
    let at = css.rfind(sel).unwrap_or_else(|| panic!("no {sel}"));
    let body = &css[at..at + css[at..].find('}').unwrap()];
    body.lines()
        .filter_map(|l| l.trim().strip_prefix("--li-")?.split_once(':'))
        .filter_map(|(k, v)| Some((k.to_string(), parse_hex(v.trim().trim_end_matches(';'))?)))
        .collect()
}

fn aa(t: &BTreeMap<String, [u8; 3]>, what: &str) {
    for (fg, bg) in PAIRS {
        let r = ratio(t[*fg], t[*bg]);
        assert!(r >= 4.5, "{what}: {fg} on {bg} = {r:.2}");
    }
}

const SEEDS: &[&[&str]] = &[
    &["#c9a84c", "#151018"],
    &["#ffff00", "#ffffff"],
    &["#0000ff", "#000000", "#00ff00", "#ff0000"],
    &["#7f7f7f", "#7f7f7f", "#808080"],
    &["#e0675f", "#2a3b4c"],
];

#[tokio::test]
async fn every_derived_default_meets_aa() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    for seeds in SEEDS {
        let s = serde_json::to_string(seeds).unwrap();
        let body =
            format!(r#"{{"default":{{"seeds":{s}}},"mode_default":"auto","user_choice":"on"}}"#);
        let put = r
            .call(
                "PUT",
                "/admin/api/skin/settings",
                Some(&owner),
                true,
                Some(&body),
            )
            .await;
        assert_eq!(put.0, 200, "{seeds:?}: {}", put.2);
        let (_, _, html) = r.call("GET", "/", None, false, None).await;
        assert!(
            html.contains("data-skin=\"diy\" data-theme=\"auto\""),
            "{seeds:?}"
        );
        let at = html.find("href=\"/skin/diy.").expect("diy sheet") + 6;
        let href = &html[at..at + html[at..].find('"').unwrap()];
        let (code, _, css) = r.call("GET", href, None, false, None).await;
        assert_eq!(code, 200, "{href}");
        aa(&block(&css, ":root, [data-theme=\"dark\"] {"), "dark");
        aa(&block(&css, "[data-theme=\"light\"] {"), "light");
        aa(&block(&css, "[data-theme=\"auto\"] {"), "auto");
        let stale = r.call("GET", "/skin/diy.0123456789abcdef.css", None, false, None);
        assert_eq!(stale.await.0, 404);

        let d = format!("{{\"seeds\":{s}}}");
        let (code, _, text) = r
            .call(
                "POST",
                "/admin/api/skin/derive",
                Some(&owner),
                true,
                Some(&d),
            )
            .await;
        assert_eq!(code, 200);
        let v = parse(&text);
        assert!(v["dark"]["nudges"].is_array() && v["light"]["tokens"]["bg"].is_string());
    }
}
