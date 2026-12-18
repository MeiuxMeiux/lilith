//! W5-01a: strict decode of the discount policy and the quote request.
use lilith_pricing::{codes, Policy, QuoteRequest};

fn policy(coupons: &str, rest: &str) -> String {
    format!(r#"{{"coupons":[{coupons}],"group_order":["g"]{rest}}}"#)
}

#[test]
fn policy_errors_table() {
    let c = |kind: &str, value: &str, group: &str| {
        format!(r#"{{"code":"X","kind":"{kind}","value":{value},"group":"{group}"}}"#)
    };
    let cases: Vec<(String, &str)> = vec![
        (policy("", r#","cap":1"#), codes::DECODE),
        (policy(&c("pct", "1", "g"), ""), codes::DECODE),
        (policy(&c("pct_bps", "0.5", "g"), ""), codes::DECODE),
        (policy(&c("pct_bps", "10001", "g"), ""), codes::BAD_BPS),
        (policy(&c("pct_bps", "-1", "g"), ""), codes::BAD_BPS),
        (policy(&c("fixed_cents", "-1", "g"), ""), codes::NEGATIVE),
        (
            policy(&c("fixed_cents", "1", "nope"), ""),
            codes::UNKNOWN_GROUP,
        ),
        (
            policy(&format!("{0},{0}", c("fixed_cents", "1", "g")), ""),
            codes::DUPLICATE,
        ),
        (policy("", r#","cap_bps":10001"#), codes::BAD_BPS),
        (policy("", r#","labour_floor_bps":10001"#), codes::BAD_BPS),
        (r#"{"group_order":["g","g"]}"#.into(), codes::DUPLICATE),
    ];
    for (json, want) in cases {
        let got = Policy::from_json(&json).expect_err(&json);
        assert_eq!(got.code, want, "{json} -> {got}");
    }
    Policy::from_json(&policy(&c("pct_bps", "10000", "g"), r#","cap_bps":0"#)).expect("ok");
}

#[test]
fn request_errors_table() {
    for bad in [
        r#"{"lines":[],"x":1}"#,
        r#"{"lines":[{"sku":"A","qty":1,"note":"x"}]}"#,
        r#"{"lines":[{"sku":"A","qty":-1}]}"#,
        r#"{"lines":[{"sku":"A","qty":1.0}]}"#,
        r#"{"coupons":[]}"#,
    ] {
        assert_eq!(
            QuoteRequest::from_json(bad).expect_err(bad).code,
            codes::DECODE
        );
    }
}
