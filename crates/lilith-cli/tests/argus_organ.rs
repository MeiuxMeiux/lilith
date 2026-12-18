//! W4-06b: `lilith add argus` drops the web doctor recipes (create-only), records the organ,
//! the product justfile imports them, and a repeat is a no-op.
mod common;
use common::{lilith, new_json};
use std::fs;
use std::process::Command;

#[test]
fn add_argus_writes_recipes_and_records_the_organ() {
    let t = tempfile::tempdir().expect("tempdir");
    let n = t.path().join("n");
    let (code, v) = new_json(&n, &[]);
    assert_eq!(code, 0, "{v}");
    assert!(!n.join("ops/just/argus.just").exists(), "argus is opt-in");
    let d = n.to_str().expect("utf8");
    let add = || lilith(&["add", "argus", "--dir", d, "--json"]);
    let out = add();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let just = fs::read_to_string(n.join("ops/just/argus.just")).expect("argus.just");
    assert!(
        !just.contains("{{title}}") && !just.contains("{{domain}}"),
        "{just}"
    );
    for want in [
        "web-doctor",
        "lilith doctor web",
        "--lighthouse",
        "--floor 90",
        "127.0.0.1",
    ] {
        assert!(just.contains(want), "{want}: {just}");
    }
    let toml = fs::read_to_string(n.join("lilith.toml")).expect("lilith.toml");
    assert!(toml.contains("\"argus\""), "{toml}");
    let jf = fs::read_to_string(n.join("justfile")).expect("justfile");
    assert!(jf.contains("import? 'ops/just/argus.just'"), "{jf}");
    let again = add();
    assert!(again.status.success(), "repeat add");
    assert_eq!(
        fs::read_to_string(n.join("ops/just/argus.just")).expect("re"),
        just
    );
    // the recipes parse and list (just is a dev dependency of every product)
    if let Ok(o) = Command::new("just").arg("--list").current_dir(&n).output() {
        let list = String::from_utf8_lossy(&o.stdout);
        assert!(
            o.status.success() && list.contains("web-doctor") && list.contains("web-lighthouse"),
            "{list}"
        );
    }
}
