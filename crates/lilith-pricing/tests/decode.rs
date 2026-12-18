//! W5-01a: strict decode. Unknown keys, wrong types, floats, negatives, bad
//! versions and dangling references are typed errors with stable codes.
use lilith_pricing::{codes, PriceBook};

const ITEM: &str = r#"{"sku":"A","name":"Nocturne A","unit_cents":100,"category":"software"}"#;
const ITEM_B: &str = r#"{"sku":"B","name":"Nocturne B","unit_cents":50,"category":"software"}"#;

fn book(items: &str, rest: &str) -> String {
    format!(r#"{{"version":1,"items":[{items}]{rest}}}"#)
}

#[test]
fn book_errors_table() {
    let two = format!("{ITEM},{ITEM_B}");
    let cases: Vec<(String, &str)> = vec![
        (book(ITEM, r#","extra":1"#), codes::DECODE),
        (r#"{"items":[]}"#.into(), codes::DECODE),
        (
            book(
                &ITEM.replace(r#""category""#, r#""colour":1,"category""#),
                "",
            ),
            codes::DECODE,
        ),
        (book(&ITEM.replace("100", r#""100""#), ""), codes::DECODE),
        (book(&ITEM.replace("100", "1.5"), ""), codes::DECODE),
        (book(&ITEM.replace("100", "-1"), ""), codes::NEGATIVE),
        (
            book(ITEM, "").replace(r#""version":1"#, r#""version":2"#),
            codes::VERSION,
        ),
        (book(&format!("{ITEM},{ITEM}"), ""), codes::DUPLICATE),
        (
            book(&ITEM.replace(r#""sku":"A""#, r#""sku":"""#), ""),
            codes::DUPLICATE,
        ),
        (
            book(
                &ITEM.replace(r#""category""#, r#""min_qty":0,"category""#),
                "",
            ),
            codes::QTY,
        ),
        (book(ITEM, r#","knobs":{"Z":[]}"#), codes::UNKNOWN_SKU),
        (
            book(ITEM, r#","knobs":{"A":[{"id":"k","delta_cents":-5}]}"#),
            codes::NEGATIVE,
        ),
        (
            book(
                ITEM,
                r#","knobs":{"A":[{"id":"k","delta_cents":5},{"id":"k","delta_cents":6}]}"#,
            ),
            codes::DUPLICATE,
        ),
        (
            book(ITEM, r#","knobs":{"A":[{"id":"k","delta_cents":5,"x":0}]}"#),
            codes::DECODE,
        ),
        (
            book(
                &two,
                r#","combos":[{"id":"c","skus":["A","Z"],"off_bps":10}]"#,
            ),
            codes::UNKNOWN_SKU,
        ),
        (
            book(
                &two,
                r#","combos":[{"id":"c","skus":["A","B"],"off_bps":10001}]"#,
            ),
            codes::BAD_BPS,
        ),
        (
            book(
                &two,
                r#","combos":[{"id":"c","skus":["A","B"],"off_bps":-1}]"#,
            ),
            codes::DECODE,
        ),
        (
            book(&two, r#","combos":[{"id":"c","skus":["A"],"off_bps":10}]"#),
            codes::BAD_COMBO,
        ),
        (
            book(
                &two,
                r#","combos":[{"id":"c","skus":["A","A"],"off_bps":10}]"#,
            ),
            codes::BAD_COMBO,
        ),
        (
            book(
                &two,
                r#","combos":[{"id":"c","skus":["A","B"],"off_bps":1},{"id":"c","skus":["A","B"],"off_bps":2}]"#,
            ),
            codes::DUPLICATE,
        ),
        ("not json".into(), codes::DECODE),
    ];
    for (json, want) in cases {
        let got = PriceBook::from_json(&json).expect_err(&json);
        assert_eq!(got.code, want, "{json} -> {got}");
    }
    let ok = book(
        &two,
        r#","combos":[{"id":"c","skus":["A","B"],"off_bps":10000}]"#,
    );
    PriceBook::from_json(&ok).expect("valid book");
}
