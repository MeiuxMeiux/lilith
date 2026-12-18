//! Test rig: a temp-file store migrated through lilith-store's runner, a hand-advanced
//! clock, a reversible test seal, and an ICS validator for the RFC 5545 rules we rely on.
#![allow(dead_code)]

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use lilith_plugin_calendar::{Calendar, CalendarPlugin, Fetch, FetchFail, Seal, PLUGIN};
use lilith_sdk::Plugin;
use lilith_store::migrate::{self, Migration};
use lilith_store::Store;

/// 2026-11-21T10:00:00Z.
pub const NOW: i64 = 1_795_219_200_000 + 10 * 3_600_000;
pub const HOUR: i64 = 3_600_000;
pub const DAY: i64 = 24 * HOUR;
pub const URL: &str = "https://calendar.google.com/calendar/ical/nocturne/private-abc/basic.ics";

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub cal: Calendar,
    pub clock: Arc<AtomicI64>,
}

impl Rig {
    pub fn advance(&self, ms: i64) {
        self.clock.fetch_add(ms, Ordering::SeqCst);
    }
}

pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("calendar.sqlite3");
    let ms: Vec<Migration> = CalendarPlugin
        .migrations()
        .iter()
        .map(|m| Migration::new(PLUGIN, m.version, m.sql).unwrap())
        .collect();
    migrate::run(&db, &ms).unwrap();
    let store = Store::open(&db).unwrap();
    let clock = Arc::new(AtomicI64::new(NOW));
    let c = clock.clone();
    let cal = Calendar::new(
        store.clone(),
        Arc::new(move || c.load(Ordering::SeqCst)),
        "Nocturne",
        "nocturne.example",
    );
    Rig {
        dir,
        store,
        cal,
        clock,
    }
}

/// Reversible marker seal: the stored bytes never equal the plain address.
pub struct TestSeal;
impl Seal for TestSeal {
    fn seal(&self, p: &[u8]) -> Result<Vec<u8>, String> {
        Ok(p.iter().map(|b| b ^ 0x5a).collect())
    }
    fn open(&self, s: &[u8]) -> Result<Vec<u8>, String> {
        Ok(s.iter().map(|b| b ^ 0x5a).collect())
    }
}

/// Canned answers in order; records the URLs asked for.
#[derive(Default)]
pub struct Canned {
    pub answers: Mutex<Vec<Result<Vec<u8>, FetchFail>>>,
    pub asked: Mutex<Vec<String>>,
}
impl Canned {
    pub fn new(a: Vec<Result<Vec<u8>, FetchFail>>) -> Self {
        Self {
            answers: Mutex::new(a),
            asked: Mutex::default(),
        }
    }
}
impl Fetch for Canned {
    fn get(&self, url: &str) -> Result<Vec<u8>, FetchFail> {
        self.asked.lock().unwrap().push(url.into());
        let mut a = self.answers.lock().unwrap();
        if a.is_empty() {
            Err(FetchFail::Network)
        } else {
            a.remove(0)
        }
    }
}

/// RFC 5545 checks: CRLF only, <=75 octets a line, balanced BEGIN/END, VERSION +
/// PRODID, and UID + DTSTAMP + DTSTART in every VEVENT. Returns the VEVENT count.
pub fn validate(ics: &str) -> usize {
    assert!(ics.ends_with("\r\n"), "ends with CRLF");
    assert!(
        !ics.replace("\r\n", "").contains(['\r', '\n']),
        "bare CR or LF"
    );
    let lines: Vec<&str> = ics.split("\r\n").filter(|l| !l.is_empty()).collect();
    for l in &lines {
        assert!(l.len() <= 75, "line over 75 octets: {l:?}");
    }
    let mut logical: Vec<String> = Vec::new();
    for l in lines {
        match l.strip_prefix(' ') {
            Some(rest) => logical.last_mut().unwrap().push_str(rest),
            None => logical.push(l.to_string()),
        }
    }
    assert_eq!(logical.first().map(String::as_str), Some("BEGIN:VCALENDAR"));
    assert_eq!(logical.last().map(String::as_str), Some("END:VCALENDAR"));
    assert!(logical.iter().any(|l| l == "VERSION:2.0"));
    assert!(logical.iter().any(|l| l.starts_with("PRODID:")));
    let (mut events, mut open) = (0, None::<Vec<String>>);
    for l in logical {
        if l == "BEGIN:VEVENT" {
            assert!(open.is_none(), "nested VEVENT");
            open = Some(Vec::new());
        } else if l == "END:VEVENT" {
            let props = open.take().expect("END without BEGIN");
            for need in ["UID:", "DTSTAMP:", "DTSTART:"] {
                assert!(
                    props.iter().any(|p| p.starts_with(need)),
                    "VEVENT lacks {need}"
                );
            }
            events += 1;
        } else if let Some(p) = open.as_mut() {
            p.push(l);
        }
    }
    assert!(open.is_none(), "unclosed VEVENT");
    events
}
