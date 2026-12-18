//! W4-06a ratchet: no stored value warns; `--ratchet-write` records (create_new); growth
//! fails; writing again accepts it and keeps the old file as `.bak` (nothing truncated).
#[path = "doctor_web/fx.rs"]
mod fx;
use fx::*;

const URL: &str = "https://nocturne.example/";

#[test]
fn ratchet_records_holds_and_catches_growth() {
    let t = tempfile::tempdir().expect("tempdir");
    let p = t.path();
    site(p, "https://nocturne.example", SAFE, GOOD);
    og(p);
    let args = [URL, "--ratchet", "ratchet.json"];
    let (code, v) = run(p, &args);
    assert_eq!((code, status(&v, "ratchet")), (0, "warn"), "{v}");
    assert!(
        !p.join("ratchet.json").exists(),
        "read-only without --ratchet-write"
    );

    let (code, v) = run(p, &[URL, "--ratchet", "ratchet.json", "--ratchet-write"]);
    assert_eq!((code, status(&v, "ratchet")), (0, "pass"), "{v}");
    let first = std::fs::read_to_string(p.join("ratchet.json")).expect("ratchet");
    assert!(
        first.contains(URL) && first.contains("\"images\": 2"),
        "{first}"
    );
    let (code, v) = run(p, &args);
    assert_eq!((code, status(&v, "ratchet")), (0, "pass"), "{v}");

    // The page grows: a fresh replay dir serves a bigger copy of the same url.
    let t2 = tempfile::tempdir().expect("tempdir");
    let big = GOOD.replace("</body>", "<p>more words</p></body>");
    site(t2.path(), "https://nocturne.example", SAFE, &big);
    og(t2.path());
    std::fs::copy(p.join("ratchet.json"), t2.path().join("ratchet.json")).expect("copy");
    let (code, v) = run(t2.path(), &args);
    assert_eq!((code, status(&v, "ratchet")), (5, "fail"), "{v}");

    let (code, v) = run(
        t2.path(),
        &[URL, "--ratchet", "ratchet.json", "--ratchet-write"],
    );
    assert_eq!((code, status(&v, "ratchet")), (0, "pass"), "{v}");
    let bak = std::fs::read_to_string(t2.path().join("ratchet.json.bak")).expect("bak kept");
    assert_eq!(bak, first, "old ratchet kept byte for byte");
    let (code, _) = run(t2.path(), &args);
    assert_eq!(code, 0, "accepted growth now holds");
}

#[test]
fn ratchet_write_keeps_other_urls() {
    let t = tempfile::tempdir().expect("tempdir");
    let p = t.path();
    site(p, "https://nocturne.example", SAFE, GOOD);
    og(p);
    let other = r#"{"https://other.nocturne.example/": {"page_bytes": 7, "images": 1}}"#;
    std::fs::write(p.join("ratchet.json"), other).expect("seed");
    let (code, _) = run(p, &[URL, "--ratchet", "ratchet.json", "--ratchet-write"]);
    assert_eq!(code, 0);
    let now = std::fs::read_to_string(p.join("ratchet.json")).expect("read");
    assert!(
        now.contains("other.nocturne.example") && now.contains(URL),
        "{now}"
    );
    assert_eq!(
        std::fs::read_to_string(p.join("ratchet.json.bak")).expect("bak"),
        other
    );
}
