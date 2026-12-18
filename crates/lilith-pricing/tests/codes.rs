//! W5-01a: error codes are listed, unique and stable; no floating point anywhere
//! in src/ (recursive grep).
use lilith_pricing::codes;
use std::collections::BTreeSet;

#[test]
fn codes_are_listed_unique_and_stable() {
    let want = [
        "pricing.decode",
        "pricing.version",
        "pricing.negative",
        "pricing.duplicate",
        "pricing.unknown_sku",
        "pricing.unknown_knob",
        "pricing.bad_bps",
        "pricing.bad_combo",
        "pricing.qty",
        "pricing.unknown_coupon",
        "pricing.unknown_group",
        "pricing.group_conflict",
        "pricing.overflow",
        "pricing.too_many_lines",
        "pricing.invariant",
    ];
    assert_eq!(codes::ALL, want.as_slice(), "append-only; update on add");
    let set: BTreeSet<_> = codes::ALL.iter().collect();
    assert_eq!(set.len(), codes::ALL.len());
}

#[test]
fn no_floats_in_src() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let (f32s, f64s) = (["f", "32"].concat(), ["f", "64"].concat());
    let mut stack = vec![dir];
    let mut seen = 0;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).expect("read src") {
            let path = e.expect("entry").path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("read file");
            seen += 1;
            for (n, line) in text.lines().enumerate() {
                assert!(
                    !line.contains(&f32s) && !line.contains(&f64s),
                    "float type in {}:{}",
                    path.display(),
                    n + 1
                );
            }
        }
    }
    assert!(seen >= 8, "grep must see every src file, saw {seen}");
}
