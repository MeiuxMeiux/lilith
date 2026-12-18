//! W4-01: `lilith lint prose <file> [--kind K]` prints hits + verdict and exits 0 for
//! clean or light, 1 for heavy, 2 for bad input. Temp dirs only; the file is never changed.
use std::path::Path;
use std::process::{Command, Output};

fn lint(cwd: &Path, args: &[&str]) -> (Output, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .arg("lint")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run lilith lint");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (out, text)
}

fn write(dir: &Path, name: &str, body: &str) -> String {
    std::fs::write(dir.join(name), body).expect("write fixture");
    name.to_string()
}

#[test]
fn clean_file_exits_zero_with_verdict() {
    let d = tempfile::tempdir().expect("tempdir");
    let f = write(
        d.path(),
        "ok.md",
        &"Nocturne keeps notes on your device. ".repeat(30),
    );
    let (out, text) = lint(d.path(), &["prose", &f]);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("verdict clean"), "{text}");
}

#[test]
fn heavy_file_exits_one_and_lists_hits() {
    let d = tempfile::tempdir().expect("tempdir");
    let body = "Great question! In today's fast-paced world, Nocturne is\nnot just an app, \
        but a tapestry \u{2014} a testament to design. I hope this helps!";
    let f = write(d.path(), "slop.md", body);
    let (out, text) = lint(d.path(), &["prose", &f, "--kind", "news"]);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(
        text.contains("slop.md:1:1  leak.reply-frame  [wrapper leak]  +10"),
        "{text}"
    );
    assert!(text.contains("slop.md:2:1  contrast.not-but"), "{text}");
    assert!(
        text.contains("kind news") && text.contains("verdict heavy"),
        "{text}"
    );
    let after = std::fs::read_to_string(d.path().join(&f)).expect("read back");
    assert_eq!(after, body, "momus must never rewrite the file");
}

#[test]
fn light_file_exits_zero() {
    let d = tempfile::tempdir().expect("tempdir");
    let body = format!(
        "{}Nocturne is fast \u{2014} and quiet.",
        "Sync runs when you ask. ".repeat(40)
    );
    let f = write(d.path(), "light.md", &body);
    let (out, text) = lint(d.path(), &["prose", &f, "--kind", "news"]);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(
        text.contains("dash.em") && text.contains("verdict light"),
        "{text}"
    );
}

#[test]
fn bad_input_exits_two() {
    let d = tempfile::tempdir().expect("tempdir");
    let f = write(d.path(), "a.md", "Nocturne.");
    std::fs::write(d.path().join("bin.dat"), [0xff, 0xfe, 0x00]).expect("write");
    for args in [
        vec![],
        vec!["code", "a.md"],
        vec!["prose"],
        vec!["prose", "missing.md"],
        vec!["prose", "bin.dat"],
        vec!["prose", &f, "--kind", "poem"],
        vec!["prose", &f, "--kind"],
        vec!["prose", &f, "--fix"],
        vec!["prose", &f, "b.md"],
    ] {
        let (out, _) = lint(d.path(), &args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(!out.stderr.is_empty(), "{args:?}: no message");
    }
}
