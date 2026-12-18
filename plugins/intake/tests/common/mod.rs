//! Test rig: a temp-file store migrated through lilith-store's runner (the host's path),
//! a hand-advanced clock, settings the test can rewrite live, and a "Nocturne" price book.
#![allow(dead_code)]

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use jiff::civil::date;
use jiff::tz::TimeZone;
use lilith_anansi::Verdict;
use lilith_plugin_intake::{Intake, IntakePlugin, NewInquiry, PLUGIN};
use lilith_pricing::{Policy, PriceBook, QuoteRequest};
use lilith_sdk::Plugin;
use lilith_store::migrate::{self, Migration};
use lilith_store::{Store, Ulid};

/// 2026-11-21T10:00:00Z (a Saturday).
pub const NOW: i64 = 1_795_219_200_000 + 10 * 3_600_000;
pub const HOUR: i64 = 3_600_000;
pub const DAY: i64 = 24 * HOUR;
pub const TZ: &str = "America/New_York";

/// Owner tz New York, Mon-Fri 09:00-17:00, 1h slots, 24h lead, two a day, Thanksgiving off.
pub const SETTINGS: &str = r#"{"tz":"America/New_York","slot_minutes":60,"lead_hours":24,
  "max_per_day":2,"blocked":"2026-11-26",
  "hours":{"mon_open":"09:00","mon_close":"17:00","tue_open":"09:00","tue_close":"17:00",
  "wed_open":"09:00","wed_close":"17:00","thu_open":"09:00","thu_close":"17:00",
  "fri_open":"09:00","fri_close":"17:00","sat_open":"","sun_open":""}}"#;

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub store: Store,
    pub intake: Intake,
    pub clock: Arc<AtomicI64>,
    pub settings: Arc<Mutex<String>>,
}

impl Rig {
    pub fn advance(&self, ms: i64) {
        self.clock.fetch_add(ms, Ordering::SeqCst);
    }
    /// Save new settings (what the host's settings PUT does); no restart.
    pub fn save(&self, json: &str) {
        *self.settings.lock().unwrap() = json.into();
    }
    pub fn inquiry(&self) -> Ulid {
        let n = NewInquiry {
            contact: "ada@nocturne.example",
            need: "Nocturne guided setup for a small studio",
            source: "site:contact",
        };
        self.intake.submit(&n, Verdict::Ham).unwrap()
    }
    /// A new inquiry with a quote valid for `valid_ms`.
    pub fn quoted(&self, valid_ms: i64) -> Ulid {
        let id = self.inquiry();
        self.intake
            .quote(id, &book(), &policy(), &request(), valid_ms)
            .unwrap();
        id
    }
}

pub fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("intake.sqlite3");
    let ms: Vec<Migration> = IntakePlugin
        .migrations()
        .iter()
        .map(|m| Migration::new(PLUGIN, m.version, m.sql).unwrap())
        .collect();
    migrate::run(&db, &ms).unwrap();
    let store = Store::open(&db).unwrap();
    let clock = Arc::new(AtomicI64::new(NOW));
    let settings = Arc::new(Mutex::new(SETTINGS.to_string()));
    let (c, s) = (clock.clone(), settings.clone());
    let intake = Intake::with_clock(
        store.clone(),
        Arc::new(move || Some(s.lock().unwrap().clone())),
        Arc::new(move || c.load(Ordering::SeqCst)),
    );
    Rig {
        dir,
        store,
        intake,
        clock,
        settings,
    }
}

/// UTC ms of an owner-local (New York) wall time.
pub fn local(y: i16, m: i8, d: i8, h: i8, min: i8) -> i64 {
    let tz = TimeZone::get(TZ).unwrap();
    date(y, m, d)
        .at(h, min, 0, 0)
        .to_zoned(tz)
        .unwrap()
        .timestamp()
        .as_millisecond()
}

pub fn book() -> PriceBook {
    PriceBook::from_json(
        r#"{"version":1,"items":[
        {"sku":"NOC-SETUP","name":"Nocturne guided setup (hour)","unit_cents":8000,"category":"labour"},
        {"sku":"NOC-APP","name":"Nocturne desktop licence","unit_cents":4900,"category":"software"}]}"#,
    )
    .unwrap()
}

pub fn policy() -> Policy {
    Policy::from_json(r#"{"coupons":[],"group_order":[],"labour_floor_bps":0}"#).unwrap()
}

pub fn request() -> QuoteRequest {
    QuoteRequest::from_json(r#"{"lines":[{"sku":"NOC-SETUP","qty":2},{"sku":"NOC-APP","qty":1}]}"#)
        .unwrap()
}
