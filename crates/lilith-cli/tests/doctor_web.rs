//! W4-06a/b `lilith doctor web`: canned pages + headers replayed through lilith-egress
//! (no live network). Every check has a pass and a non-pass case; any fail exits 5,
//! warn-only exits 0; the envelopes match tests/doctor_web/{good,bad}.json.
#[path = "doctor_web/fx.rs"]
mod fx;
use fx::*;

const GOOD_URL: &str = "https://nocturne.example/";

#[test]
fn good_site_passes_every_check() {
    let t = tempfile::tempdir().expect("tempdir");
    site(t.path(), "https://nocturne.example", SAFE, GOOD);
    og(t.path());
    skin(t.path());
    std::fs::write(
        t.path().join("budget.json"),
        r#"{"page_bytes": 100000, "images": 5}"#,
    )
    .expect("budget");
    let (code, v) = run(
        t.path(),
        &[GOOD_URL, "--skin", "skin.css", "--budget", "budget.json"],
    );
    assert_eq!(code, 0, "{v}");
    let rows = v["data"]["checks"].as_array().expect("checks");
    assert!(rows.iter().all(|c| c["status"] == "pass"), "{v}");
    assert_eq!(v["data"]["summary"]["pass"], rows.len());
    golden("good", &v);
}

#[test]
fn bad_site_fails_each_check_and_exits_5() {
    let t = tempfile::tempdir().expect("tempdir");
    bad_site(t.path());
    let p = t.path();
    std::fs::write(
        p.join("skin.css"),
        ":root {\n  --li-bg: #888888;\n  --li-text: #777777;\n}\n",
    )
    .expect("skin");
    std::fs::write(p.join("budget.json"), r#"{"page_bytes": 10, "images": 1}"#).expect("budget");
    let url = "https://bad.nocturne.example/";
    std::fs::write(
        p.join("ratchet.json"),
        format!(r#"{{"{url}": {{"page_bytes": 1, "images": 0}}}}"#),
    )
    .expect("ratchet");
    let args = [
        url,
        "--skin",
        "skin.css",
        "--budget",
        "budget.json",
        "--ratchet",
        "ratchet.json",
    ];
    let (code, v) = run(p, &args);
    assert_eq!(code, 5, "{v}");
    assert_eq!(v["error"]["code"], "guard");
    for id in [
        "meta.title",
        "meta.og",
        "meta.og_image",
        "headings",
        "images.alt",
        "images",
        "dotfiles.env",
        "contrast",
        "budgets",
        "ratchet",
    ] {
        assert_eq!(status(&v, id), "fail", "{id}: {v}");
    }
    for id in [
        "meta.description",
        "meta.canonical",
        "meta.twitter",
        "headers.csp",
        "headers.nosniff",
        "headers.framing",
        "headers.hsts",
        "dotfiles.git",
        "sitemap",
    ] {
        assert_eq!(status(&v, id), "warn", "{id}: {v}");
    }
    assert!(
        !v.to_string().contains("SECRET=nocturne-fixture"),
        "dotfile body echoed"
    );
    golden("bad", &v);
}

#[test]
fn warn_only_exits_0() {
    let t = tempfile::tempdir().expect("tempdir");
    site(
        t.path(),
        "https://warn.nocturne.example",
        &[("content-type", "text/html")],
        GOOD,
    );
    og(t.path());
    let (code, v) = run(t.path(), &["https://warn.nocturne.example/"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["ok"], true);
    assert_eq!(v["data"]["summary"]["fail"], 0);
    assert_eq!(v["data"]["summary"]["warn"], 4, "{v}");
    assert_eq!(status(&v, "headers.csp"), "warn");
    assert_eq!(status(&v, "contrast"), "pass", "no --skin = skipped");
}

#[test]
fn unreachable_page_is_one_fetch_fail() {
    let t = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(t.path().join("fx")).expect("fx");
    let (code, v) = run(t.path(), &["https://gone.nocturne.example/"]);
    assert_eq!(code, 5, "{v}");
    assert_eq!(status(&v, "fetch"), "fail");
    assert_eq!(v["data"]["checks"].as_array().map(Vec::len), Some(1));
}

#[test]
fn usage_errors_exit_2() {
    let t = tempfile::tempdir().expect("tempdir");
    for args in [
        &[][..],
        &["http://nocturne.example/"][..],
        &["not a url"][..],
        &[GOOD_URL, "--ratchet-write"][..],
        &[GOOD_URL, "--skin"][..],
        &[GOOD_URL, "--bogus"][..],
    ] {
        let (code, v) = run(t.path(), args);
        assert_eq!(code, 2, "{args:?}: {v}");
        assert_eq!(v["schema"], "lilith.cli/doctor@3");
    }
}
