//! DS-15: the host egress registry carries `calendar:import` for the listed calendar
//! hosts only, with the ICS size cap; a replayed import fetch passes, any other host,
//! plain http or an oversized body is refused before anything leaves.
#![cfg(feature = "calendar")]

use std::sync::Arc;

use lilith_egress::replay::save;
use lilith_egress::{Egress, EgressError, Request, Response, ZeroCap};
use lilith_plugin_calendar::CAP_IMPORT;
use lilithd::wire::calendar::MAX_IMPORT_BYTES;
use lilithd::wire::egress_registry;

const OK_URL: &str = "https://calendar.google.com/calendar/ical/nocturne/private-x/basic.ics";
const ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Nocturne//EN\r\nEND:VCALENDAR\r\n";

fn fixture(dir: &std::path::Path, url: &str, body: Vec<u8>) {
    let resp = Response {
        status: 200,
        url: url.into(),
        headers: vec![],
        body,
    };
    save(dir, "GET", &resp).unwrap();
}

#[test]
fn registry_lists_import_hosts_with_cap() {
    let reg = egress_registry();
    let cap = reg.get(CAP_IMPORT).expect("calendar:import registered");
    assert_eq!(cap.max_bytes, MAX_IMPORT_BYTES);
    assert!(cap.allows("calendar.google.com", 443, false));
    assert!(cap.allows("p42-caldav.icloud.com", 443, false));
    assert!(!cap.allows("nocturne.example", 443, false));
    assert!(!cap.allows("127.0.0.1", 443, false));
    assert!(!cap.allows("calendar.google.com.evil.example", 443, false));
}

#[tokio::test]
async fn import_fetch_replays_and_off_list_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    fixture(dir.path(), OK_URL, ICS.as_bytes().to_vec());
    let big = "https://outlook.live.com/owa/calendar/nocturne/big.ics";
    fixture(dir.path(), big, vec![b'x'; MAX_IMPORT_BYTES as usize + 1]);
    let eg = Egress::replay(egress_registry(), Arc::new(ZeroCap), dir.path().into());

    let ok = eg.send(Request::get(CAP_IMPORT, OK_URL)).await.unwrap();
    assert_eq!((ok.status, ok.body.as_slice()), (200, ICS.as_bytes()));

    for url in [
        "https://nocturne.example/cal.ics",
        "http://calendar.google.com/calendar/ical/x/basic.ics",
        "https://169.254.169.254/latest/meta-data",
    ] {
        let err = eg.send(Request::get(CAP_IMPORT, url)).await;
        assert!(err.is_err(), "{url} must be refused");
    }
    let too_big = eg.send(Request::get(CAP_IMPORT, big)).await;
    assert!(
        matches!(too_big, Err(EgressError::TooLarge(_))),
        "{too_big:?}"
    );
}
