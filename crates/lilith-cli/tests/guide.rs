//! W6-08 Thoth: guide lint fails on a missing or unused picture; build writes the Help
//! bundle + static reader only into --out; demo mode cannot be on in production.
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Command;

fn lilith(dir: &Path, args: &[&str]) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(args)
        .arg("--json")
        .current_dir(dir)
        .env_remove("LILITH_ENV")
        .output()
        .expect("run lilith");
    let v = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    (out.status.code().unwrap_or(-1), v)
}

fn fails(v: &Value) -> Vec<String> {
    v["data"]["checks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["status"] == "fail")
        .map(|c| c["id"].as_str().unwrap_or("").to_string())
        .collect()
}

fn repo(page: &str, shots: &[&str]) -> tempfile::TempDir {
    let d = tempfile::tempdir().expect("tmp");
    fs::create_dir_all(d.path().join("docs/guide/shots")).expect("mkdir");
    fs::write(d.path().join("docs/guide/01-start.md"), page).expect("page");
    for s in shots {
        fs::write(d.path().join("docs/guide/shots").join(s), "<svg/>").expect("shot");
    }
    d
}

const PAGE: &str =
    "# Start\n\nHello <b>there</b>.\n\n![The home screen](shots/home.svg)\n\n- one\n- two\n";

#[test]
fn missing_and_unused_pictures_fail_lint_and_build() {
    let d = repo(PAGE, &["other.svg"]);
    let (code, v) = lilith(d.path(), &["guide", "lint"]);
    assert_eq!(code, 5, "{v}");
    assert_eq!(fails(&v), ["guide.missing", "guide.unused"]);
    let (code, _) = lilith(d.path(), &["guide", "build"]);
    assert_eq!(code, 5);
    assert!(
        !d.path().join("target").exists(),
        "build wrote despite a failing lint"
    );
    let d = repo(
        "# Start\n\n![](shots/home.svg)\n![x](../secret.png)\n",
        &["home.svg"],
    );
    let (_, v) = lilith(d.path(), &["guide", "lint"]);
    assert_eq!(fails(&v), ["guide.alt", "guide.path"]);
}

#[test]
fn clean_guide_builds_help_bundle_and_escaped_reader() {
    let d = repo(PAGE, &["home.svg"]);
    let (code, v) = lilith(d.path(), &["guide", "build"]);
    assert_eq!(code, 0, "{v}");
    let out = d.path().join("target/guide");
    let help: Value =
        serde_json::from_str(&fs::read_to_string(out.join("help.json")).expect("json"))
            .expect("parse");
    assert_eq!(help["pages"][0]["title"], "Start");
    assert_eq!(help["pages"][0]["blocks"][2]["kind"], "picture");
    let html = fs::read_to_string(out.join("01-start.html")).expect("page");
    assert!(
        html.contains("&lt;b&gt;") && !html.contains("<b>"),
        "raw html leaked: {html}"
    );
    assert!(
        !html.contains("<script") && !html.contains("style="),
        "{html}"
    );
    assert!(out.join("shots/home.svg").is_file() && out.join("index.html").is_file());
}

#[test]
fn demo_mode_cannot_be_on_in_production() {
    let d = repo(PAGE, &["home.svg"]);
    fs::create_dir_all(d.path().join("ops")).expect("ops");
    fs::write(
        d.path().join("ops/demo.toml"),
        "enabled = true\npersona = \"maya\"\n",
    )
    .expect("demo");
    let (code, v) = lilith(d.path(), &["guide", "lint"]);
    assert_eq!(code, 0, "demo on in dev is a warning: {v}");
    fs::create_dir_all(d.path().join("data")).expect("data");
    fs::write(d.path().join("data/.lilith-production"), "").expect("marker");
    let (code, v) = lilith(d.path(), &["guide", "lint"]);
    assert_eq!(code, 5, "{v}");
    assert_eq!(fails(&v), ["demo"]);
}
