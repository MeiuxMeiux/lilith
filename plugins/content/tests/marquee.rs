//! DD-43 `marquee` block: lowers to the skin ribbon; too many or over-long items fall back to a
//! plain list (nothing lost); none = placeholder; search words and markdown carry the items.
use lilith_plugin_content::blocks::{lower_all, marquee, SkinBlock as S, PLACEHOLDER};
use lilith_skin::render::{MARQUEE_MAX_ITEM, MARQUEE_MAX_ITEMS};
use serde_json::json;

fn lower(items: serde_json::Value) -> Vec<S> {
    lower_all(
        &[json!({"kind": "marquee", "items": items})],
        &Default::default(),
    )
}

#[test]
fn lowers_to_the_ribbon() {
    let b = lower(json!(["Birthdays", "Prom"]));
    assert_eq!(
        b,
        vec![S::Marquee {
            items: vec!["Birthdays".into(), "Prom".into()]
        }]
    );
}

#[test]
fn bad_shapes_fall_back() {
    let long = "x".repeat(MARQUEE_MAX_ITEM + 1);
    assert!(
        matches!(&lower(json!(["ok", long]))[0], S::List { ordered: false, items } if items.len() == 2)
    );
    let many: Vec<String> = (0..=MARQUEE_MAX_ITEMS).map(|i| i.to_string()).collect();
    assert!(matches!(&lower(json!(many))[0], S::List { .. }));
    assert!(matches!(&lower(json!(["a", " "]))[0], S::List { .. }));
    assert_eq!(
        lower(json!([])),
        vec![S::Paragraph {
            text: PLACEHOLDER.into()
        }]
    );
    assert!(marquee::ok(&["a".into()]));
}

#[test]
fn markdown_is_a_bullet_list() {
    assert_eq!(
        marquee::markdown(&["Prom".into(), "Weddings".into()]),
        "- Prom\n- Weddings"
    );
}
