//! X12-02: every command's --json envelope matches its golden (success + error classes),
//! exit codes follow the one table, output is deterministic with sorted keys, and no
//! envelope carries a secret-ish field.
#[path = "common/golden.rs"]
mod golden;
use golden::*;
use serde_json::Value;

/// PLAN §10 (0 ok, 2 usage, 3 needs-human, 4 budget, 5 guard) + additions 6, 10.
const TABLE: &[(i32, &str)] = &[
    (0, "ok"),
    (1, "heavy"),
    (2, "usage"),
    (3, "needs_human"),
    (4, "budget"),
    (5, "guard"),
    (6, "conflict"),
    (10, "internal"),
];

#[test]
fn help_json_lists_the_plan_exit_table() {
    let (code, text) = run(|_| vec!["help".into(), "--json".into()]);
    assert_eq!(code, 0);
    let v: Value = serde_json::from_str(&text).expect("json");
    let got: Vec<(i64, &str)> = v["data"]["exit_codes"]
        .as_array()
        .expect("exit_codes")
        .iter()
        .map(|e| {
            (
                e["code"].as_i64().unwrap_or(-1),
                e["name"].as_str().unwrap_or(""),
            )
        })
        .collect();
    let want: Vec<(i64, &str)> = TABLE.iter().map(|(c, n)| (*c as i64, *n)).collect();
    assert_eq!(got, want);
    assert_eq!(v["data"]["contract_version"], 2);
    assert!(v["schema"].as_str().is_some_and(|s| s.ends_with("@2")));
}

#[test]
fn every_case_matches_golden_and_exit_class() {
    for (name, code, setup) in CASES {
        let (got_code, text) = run(*setup);
        assert_eq!(got_code, *code, "{name}: wrong exit code\n{text}");
        let v: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(v["ok"], Value::Bool(*code == 0), "{name}");
        let schema = v["schema"].as_str().unwrap_or_default();
        assert!(
            schema.starts_with("lilith.cli/") && schema.contains('@'),
            "{name}"
        );
        if *code != 0 {
            let class = TABLE.iter().find(|(c, _)| c == code).map(|x| x.1);
            assert_eq!(v["error"]["code"].as_str(), class, "{name}");
            assert_eq!(
                v["error"].get("needs_human").is_some(),
                *code == 3,
                "{name}"
            );
        }
        check(&format!("{name}.json"), &text);
    }
}

#[test]
fn output_is_deterministic_and_sorted() {
    fn sorted(v: &Value) -> bool {
        match v {
            Value::Object(m) => {
                let k: Vec<_> = m.keys().collect();
                k.windows(2).all(|w| w[0] < w[1]) && m.values().all(sorted)
            }
            Value::Array(a) => a.iter().all(sorted),
            _ => true,
        }
    }
    for (name, _, setup) in CASES {
        let (_, a) = run(*setup);
        assert_eq!(a, run(*setup).1, "{name} is not deterministic");
        let v: Value = serde_json::from_str(&a).expect("json");
        assert!(sorted(&v), "{name}: keys not sorted");
    }
}

#[test]
fn no_secretish_field_in_any_golden() {
    const BAD: &[&str] = &[
        "secret",
        "token",
        "password",
        "passwd",
        "api_key",
        "apikey",
        "private_key",
        "credential",
        "bearer",
        "cookie",
        "seed",
    ];
    fn walk(v: &Value, name: &str) {
        let hit = |s: &str| {
            BAD.iter()
                .find(|b| s.to_ascii_lowercase().contains(*b))
                .copied()
        };
        match v {
            Value::Object(m) => m.iter().for_each(|(k, x)| {
                assert!(hit(k).is_none(), "{name}: secret-ish key {k:?}");
                walk(x, name)
            }),
            Value::Array(a) => a.iter().for_each(|x| walk(x, name)),
            Value::String(s) => assert!(hit(s).is_none(), "{name}: secret-ish value {s:?}"),
            _ => {}
        }
    }
    let mut n = 0;
    for e in std::fs::read_dir(golden_dir())
        .expect("golden dir")
        .flatten()
    {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "json") {
            let text = std::fs::read_to_string(&p).expect("read");
            walk(
                &serde_json::from_str(&text).expect("json"),
                &p.display().to_string(),
            );
            n += 1;
        }
    }
    assert!(n >= CASES.len(), "missing golden files ({n})");
}
