//! W8-03: `lilith register` prints exact DNS rows and the owner box, writes nothing without
//! --write and then only inside the repo.
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn lilith(dir: &Path, args: &[&str], replay_dir: Option<&Path>) -> (i32, Value) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lilith"));
    c.args(args).arg("--json").current_dir(dir);
    if let Some(r) = replay_dir {
        c.env("LILITH_DOCTOR_WEB_REPLAY", r);
    }
    let out = c.output().expect("run lilith");
    (
        out.status.code().unwrap_or(-1),
        serde_json::from_slice(&out.stdout).unwrap_or(Value::Null),
    )
}

fn types(v: &Value) -> Vec<String> {
    v["data"]["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|r| r["type"].as_str().unwrap_or("").to_string())
        .collect()
}

#[test]
fn root_gets_web_and_mail_rows_and_writes_nothing() {
    let d = tempfile::tempdir().expect("tmp");
    let (code, v) = lilith(
        d.path(),
        &["register", "nocturne.example", "--ip", "192.0.2.10"],
        None,
    );
    assert_eq!(code, 0, "{v}");
    assert_eq!(types(&v), ["A", "CNAME", "TXT", "TXT", "CNAME", "TXT"]);
    let jb = v["data"]["owner_box"].as_str().expect("box");
    assert!(
        jb.contains("OWNER RUNS THIS") && jb.contains("buy nocturne.example"),
        "{jb}"
    );
    assert!(
        jb.contains("nocturne.example. 3600 IN A 192.0.2.10"),
        "{jb}"
    );
    assert_eq!(
        std::fs::read_dir(d.path()).expect("ls").count(),
        0,
        "wrote without --write"
    );
    let (_, v) = lilith(
        d.path(),
        &["register", "nocturne.example", "--mail", "receive"],
        None,
    );
    assert!(types(&v).contains(&"MX".to_string()));
}

#[test]
fn subdomain_reuses_parent_mail_and_restricted_tld_warns() {
    let d = tempfile::tempdir().expect("tmp");
    let (code, v) = lilith(
        d.path(),
        &[
            "register",
            "app.nocturne.example",
            "--parent",
            "nocturne.example",
            "--ip",
            "192.0.2.10",
        ],
        None,
    );
    assert_eq!(code, 0, "{v}");
    assert_eq!(types(&v), ["A"]);
    assert!(v["data"]["mail_from"]
        .as_str()
        .is_some_and(|m| m.starts_with("noreply@nocturne.example")));
    let (_, v) = lilith(
        d.path(),
        &["register", "nocturne.ong", "--ip", "192.0.2.10"],
        None,
    );
    assert!(
        v["data"]["warnings"][0]
            .as_str()
            .is_some_and(|w| w.contains("restricted")),
        "{v}"
    );
    let (code, _) = lilith(
        d.path(),
        &[
            "register",
            "app.other.example",
            "--parent",
            "nocturne.example",
        ],
        None,
    );
    assert_eq!(code, 2);
}

#[test]
fn write_lands_only_inside_a_product_repo_once() {
    let d = tempfile::tempdir().expect("tmp");
    let args = [
        "register",
        "nocturne.example",
        "--ip",
        "192.0.2.10",
        "--write",
    ];
    let (code, _) = lilith(d.path(), &args, None);
    assert_eq!(code, 5, "no lilith.toml = not a repo");
    std::fs::write(
        d.path().join("lilith.toml"),
        "[product]\nname = \"nocturne\"\n",
    )
    .expect("toml");
    let (code, v) = lilith(d.path(), &args, None);
    assert_eq!(code, 0, "{v}");
    let rec = std::fs::read_to_string(d.path().join("ops/register/nocturne.example.toml"))
        .expect("record");
    assert!(
        rec.contains("192.0.2.10") && !rec.contains("OWNER RUNS"),
        "{rec}"
    );
    let (code, _) = lilith(d.path(), &args, None);
    assert_eq!(code, 6, "never overwrites");
}
