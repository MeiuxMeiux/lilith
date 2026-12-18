//! Money is integer micro-dollars and time is integer ms/minutes: no f32/f64 in src.

#[test]
fn no_floats_in_src() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).expect("src dir") {
        let path = entry.expect("entry").path();
        let text = std::fs::read_to_string(&path).expect("read");
        seen += 1;
        for needle in ["f32", "f64"] {
            assert!(
                !text.contains(needle),
                "{} contains {needle}",
                path.display()
            );
        }
    }
    assert!(seen >= 10, "expected the crate sources, saw {seen}");
}
