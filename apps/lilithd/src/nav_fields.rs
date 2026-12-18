//! Registry fields a plugin's `[[nav]]` entry adds to its nav panel (H14-01 shape).

use serde_json::{json, Value};

/// Registry fields from the manifest's `[[nav]]` entry for a panel, merged into `v`.
pub(crate) fn merge_nav(v: &mut Value, nav: Option<&lilith_sdk::NavEntry>) {
    let (Some(n), Some(o)) = (nav, v.as_object_mut()) else {
        return;
    };
    let mut put = |k: &str, x: Option<Value>| {
        if let Some(x) = x {
            o.insert(k.into(), x);
        }
    };
    put("icon", n.icon.clone().map(Value::from));
    put("group", n.group.clone().map(Value::from));
    put("order", n.order.map(Value::from));
    put("perm", n.perm.clone().map(Value::from));
    put("badge", n.badge.clone().map(Value::from));
    put("tag", n.tag.clone().map(Value::from));
    put(
        "keywords",
        (!n.keywords.is_empty()).then(|| json!(n.keywords)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_nav_fields_merge_into_the_panel() {
        let n = lilith_sdk::NavEntry {
            id: "board".into(),
            label: "Board".into(),
            icon: Some("map".into()),
            group: Some("Growth".into()),
            order: Some(3),
            perm: Some("roadmap.edit".into()),
            badge: None,
            keywords: vec!["plan".into()],
            space: None,
            tag: Some("li-board".into()),
        };
        let mut v = json!({ "id": "board", "group": "Plugins" });
        merge_nav(&mut v, Some(&n));
        assert_eq!(v["group"], "Growth");
        assert_eq!(v["perm"], "roadmap.edit");
        assert_eq!(v["tag"], "li-board");
        assert_eq!(
            (v["order"].as_i64(), v["icon"].as_str()),
            (Some(3), Some("map"))
        );
        assert_eq!(v["keywords"], json!(["plan"]));
        assert!(v.get("badge").is_none());
        merge_nav(&mut v, None);
        assert_eq!(v["group"], "Growth");
    }
}
