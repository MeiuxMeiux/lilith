//! The import address guard (before storing) and the egress allowlist (at fetch): only
//! https to known calendar hosts, no credentials, ports or IP literals. The egress test
//! replays a recorded fixture written to a temp dir: nothing leaves the process.

use crate::common;

use std::sync::Arc;

use common::{rig, TestSeal, URL};
use lilith_egress::{replay, Capability, Egress, Registry, Request, ZeroCap};
use lilith_plugin_calendar::{check_url, CAP_IMPORT, IMPORT_HOSTS};

#[test]
fn check_url_accepts_calendar_hosts_only() {
    assert_eq!(check_url(URL).unwrap(), URL);
    let webcal = "webcal://p63-caldav.icloud.com/published/2/nocturne";
    assert_eq!(
        check_url(webcal).unwrap(),
        "https://p63-caldav.icloud.com/published/2/nocturne"
    );
    for bad in [
        "http://calendar.google.com/x.ics",
        "file:///etc/passwd",
        "https://127.0.0.1/x.ics",
        "https://[::1]/x.ics",
        "https://169.254.169.254/latest/meta-data",
        "https://calendar.google.com:8443/x.ics",
        "https://user:pw@calendar.google.com/x.ics",
        "https://calendar.google.com.nocturne.example/x.ics",
        "https://icloud.com/x.ics",
        "https://nocturne.example/x.ics",
        "https://localhost/x.ics",
        "https://calendar.google.com/ x.ics",
        "",
    ] {
        assert!(check_url(bad).is_err(), "{bad} must be refused");
    }
    assert!(check_url(&format!("{URL}?{}", "a".repeat(3000))).is_err());
}

#[test]
fn a_refused_address_is_never_stored() {
    let r = rig();
    assert!(r
        .cal
        .set_import("https://10.0.0.1/x.ics", &TestSeal)
        .is_err());
    let n: Vec<(i64,)> = r
        .store
        .read(|t| t.all("SELECT COUNT(*) FROM calendar_sources", []))
        .unwrap();
    assert_eq!(n[0].0, 0);
}

#[tokio::test]
async fn egress_allowlist_covers_the_import_fetch() {
    let dir = tempfile::tempdir().unwrap();
    let path = replay::fixture_path(dir.path(), "GET", URL);
    std::fs::write(
        &path,
        "status 200\ncontent-type: text/calendar\n\nBEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n",
    )
    .unwrap();
    let reg = Registry::new().with(Capability::new(CAP_IMPORT, IMPORT_HOSTS));
    let eg = Egress::replay(reg, Arc::new(ZeroCap), dir.path().to_path_buf());
    let ok = eg.send(Request::get(CAP_IMPORT, URL)).await.unwrap();
    assert_eq!(ok.status, 200);
    assert!(String::from_utf8_lossy(&ok.body).starts_with("BEGIN:VCALENDAR"));
    for denied in [
        "https://nocturne.example/x.ics",
        "https://127.0.0.1/x.ics",
        "https://169.254.169.254/latest/meta-data",
        "https://calendar.google.com.nocturne.example/x.ics",
    ] {
        assert!(
            eg.send(Request::get(CAP_IMPORT, denied)).await.is_err(),
            "{denied}"
        );
    }
    let other = eg.send(Request::get("calendar:other", URL)).await;
    assert!(other.is_err(), "undeclared capability is refused");
}
