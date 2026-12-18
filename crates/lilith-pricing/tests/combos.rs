//! W5-01a: knobs and combos (best set, no double use, deterministic ties).
use crate::common;
use common::{adj, identity, open_policy, q, req};
use lilith_pricing::{codes, quote, PriceBook};

type Lines<'a> = &'a [(&'a str, u32, &'a [&'a str])];

#[test]
fn knobs_add_to_unit_then_multiply_by_qty() {
    let r = q(
        &[("NOC-APP", 2, &["seats5", "priority"])],
        &[],
        &open_policy(),
    );
    assert_eq!(r.lines[0].unit_cents, 4900 + 2000 + 1000);
    assert_eq!(r.lines[0].list_cents, 7900 * 2);
    assert_eq!((r.subtotal_cents, r.total_cents), (15_800, 15_800));
    assert!(r.adjustments.is_empty());
}

#[test]
fn line_errors_table() {
    let b = common::book();
    let p = open_policy();
    let cases: [(Lines, &str); 5] = [
        (&[("NOC-NONE", 1, &[])], codes::UNKNOWN_SKU),
        (&[("NOC-APP", 0, &[])], codes::QTY),
        (&[("NOC-SEAT", 2, &[])], codes::QTY),
        (&[("NOC-APP", 1, &["weekend"])], codes::UNKNOWN_KNOB),
        (&[("NOC-APP", 1, &["seats5", "seats5"])], codes::DUPLICATE),
    ];
    for (lines, want) in cases {
        let got = quote(&b, &req(lines, &[]), &p).expect_err(want);
        assert_eq!(got.code, want);
    }
    let many = vec![("NOC-THEME", 1, &[][..]); 17];
    let got = quote(&b, &req(&many, &[]), &p).expect_err("17 lines");
    assert_eq!(got.code, codes::TOO_MANY_LINES);
    assert_eq!(q(&[("NOC-SEAT", 3, &[])], &[], &p).total_cents, 3600);
    let huge = PriceBook::from_json(&format!(
        r#"{{"version":1,"items":[{{"sku":"H","name":"Nocturne max","unit_cents":{},"category":"x"}}]}}"#,
        i64::MAX
    ))
    .expect("book");
    let got = quote(&huge, &req(&[("H", 2, &[])], &[]), &p).expect_err("overflow");
    assert_eq!(got.code, codes::OVERFLOW);
}

#[test]
fn combo_needs_every_sku() {
    let p = open_policy();
    assert!(q(&[("NOC-APP", 1, &[])], &[], &p).adjustments.is_empty());
    let r = q(&[("NOC-APP", 1, &[]), ("NOC-SYNC", 1, &[])], &[], &p);
    assert_eq!(adj(&r), [("combo:bundle-core".to_string(), 735 + 225)]);
    assert_eq!(r.total_cents, 6400 - 960);
    identity(&r);
}

#[test]
fn best_set_beats_greedy() {
    // Greedy would take bundle-core (960); the best set is starter + theme-sync.
    let lines: Lines = &[
        ("NOC-APP", 1, &[]),
        ("NOC-SYNC", 1, &[]),
        ("NOC-THEME", 1, &[]),
        ("NOC-SETUP", 1, &[]),
    ];
    let r = q(lines, &[], &open_policy());
    let want = [
        ("combo:bundle-starter".to_string(), 490 + 800),
        ("combo:theme-sync".to_string(), 300 + 180),
    ];
    assert_eq!(adj(&r), want);
    identity(&r);
}

#[test]
fn no_line_is_used_twice() {
    let p = open_policy();
    let one = q(
        &[
            ("NOC-APP", 1, &[]),
            ("NOC-APP", 1, &[]),
            ("NOC-SYNC", 1, &[]),
        ],
        &[],
        &p,
    );
    assert_eq!(adj(&one), [("combo:bundle-core".to_string(), 960)]);
    let lines: Lines = &[
        ("NOC-APP", 1, &[]),
        ("NOC-SYNC", 1, &[]),
        ("NOC-APP", 1, &[]),
        ("NOC-SYNC", 1, &[]),
    ];
    let two = q(lines, &[], &p);
    assert_eq!(two.adjustments.len(), 2);
    assert_eq!(two.total_cents, 12_800 - 1920);
    for l in &two.lines {
        assert!(
            l.net_cents < l.list_cents,
            "every line in exactly one combo"
        );
    }
}

fn tie_book(combos: &str) -> PriceBook {
    let items = r#"{"sku":"A","name":"Nocturne A","unit_cents":1000,"category":"x"},
        {"sku":"B","name":"Nocturne B","unit_cents":500,"category":"x"},
        {"sku":"C","name":"Nocturne C","unit_cents":500,"category":"x"}"#;
    PriceBook::from_json(&format!(
        r#"{{"version":1,"items":[{items}],"combos":[{combos}]}}"#
    ))
    .expect("tie book")
}

#[test]
fn ties_are_deterministic_whatever_the_book_order() {
    let ab = r#"{"id":"x-ab","skus":["A","B"],"off_bps":1000}"#;
    let ac = r#"{"id":"a-ac","skus":["A","C"],"off_bps":1000}"#;
    let r = req(&[("A", 1, &[]), ("B", 1, &[]), ("C", 1, &[])], &[]);
    for combos in [format!("{ab},{ac}"), format!("{ac},{ab}")] {
        let got = quote(&tie_book(&combos), &r, &open_policy()).expect("quote");
        assert_eq!(adj(&got), [("combo:a-ac".to_string(), 150)]);
    }
}
