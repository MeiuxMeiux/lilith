//! ICS output validates against RFC 5545's shape: CRLF lines of at most 75 octets,
//! balanced BEGIN/END, required VEVENT properties, TEXT escaping that round-trips.

use crate::common;

use common::{gig, rig, send, NOW};

fn unfold(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in s.split("\r\n").filter(|l| !l.is_empty()) {
        match line.strip_prefix(' ') {
            Some(rest) => out.last_mut().unwrap().push_str(rest),
            None => out.push(line.to_string()),
        }
    }
    out
}

fn unescape(s: &str) -> String {
    s.replace("\\n", "\n")
        .replace("\\,", ",")
        .replace(r"\;", ";")
        .replace("\\\\", "\\")
}

#[tokio::test]
async fn feed_is_a_valid_calendar() {
    let r = rig("events_ics");
    let title = "Nocturne: Ünder; the, Bridge \\ all night long — ".repeat(3);
    let id = r
        .svc
        .create("ed", &gig(&title, NOW + 86_400_000, "Europe/Berlin"))
        .unwrap();
    r.svc
        .create("ed", &gig("Nocturne Two", NOW + 2 * 86_400_000, "UTC"))
        .unwrap();
    let (code, body) = send(&r.svc, "GET", "/feed.ics", None, None).await;
    assert_eq!(code, 200);
    assert!(body.ends_with("\r\n") && !body.replace("\r\n", "").contains('\n'));
    for raw in body.split("\r\n") {
        assert!(raw.len() <= 75, "over 75 octets: {raw}");
    }
    let lines = unfold(&body);
    assert_eq!(lines.first().map(String::as_str), Some("BEGIN:VCALENDAR"));
    assert_eq!(lines.last().map(String::as_str), Some("END:VCALENDAR"));
    assert!(lines.contains(&"VERSION:2.0".to_string()));
    assert!(lines.iter().any(|l| l.starts_with("PRODID:")));
    let begins = lines.iter().filter(|l| *l == "BEGIN:VEVENT").count();
    let ends = lines.iter().filter(|l| *l == "END:VEVENT").count();
    assert_eq!((begins, ends), (2, 2));
    for prop in ["UID:", "DTSTAMP:", "DTSTART:", "DTEND:", "SUMMARY:"] {
        assert_eq!(
            lines.iter().filter(|l| l.starts_with(prop)).count(),
            2,
            "{prop}"
        );
    }
    assert!(lines.contains(&format!("UID:{id}@nocturne.example")));
    let summary = lines.iter().find(|l| l.contains("Ünder")).unwrap();
    assert_eq!(
        unescape(summary.strip_prefix("SUMMARY:").unwrap()),
        title.trim()
    );
    let start = lines.iter().find(|l| l.starts_with("DTSTART:")).unwrap();
    assert!(start.ends_with('Z') && start.len() == "DTSTART:20270116T120000Z".len());
}
