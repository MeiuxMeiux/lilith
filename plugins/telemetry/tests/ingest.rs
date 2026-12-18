//! Ingest: declared events fold into daily aggregates; undeclared events and props
//! outside their declaration are dropped and counted per reason.

use crate::common;

use common::{batch, ev, rows, telemetry, NOCTURNE_A};
use lilith_plugin_telemetry::{Error, Report};
use serde_json::json;

#[test]
fn declared_events_aggregate_per_day() {
    let (t, s, _) = telemetry("ingest_ok");
    let open = || {
        ev(
            "app.opened",
            json!({ "platform": "linux", "channel": "stable" }),
        )
    };
    let r = t.ingest(&batch(NOCTURNE_A, vec![open(), open()])).unwrap();
    assert_eq!(
        r,
        Report {
            accepted: 2,
            rejected: 0
        }
    );
    let all = rows(&s);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].1, "app.opened");
    assert_eq!(all[0].2, r#"{"channel":"stable","platform":"linux"}"#);
    assert_eq!(all[0].3, 2);
    assert!(!all[0].0.contains("nocturne"), "install id is never stored");
    let totals = t.totals(t.today()).unwrap();
    assert_eq!(totals, vec![("app.opened".into(), all[0].2.clone(), 2)]);
}

#[test]
fn undeclared_event_is_dropped_and_counted() {
    let (t, s, _) = telemetry("ingest_undeclared");
    let r = t
        .ingest(&batch(
            NOCTURNE_A,
            vec![ev("nocturne.secret_usage", json!({}))],
        ))
        .unwrap();
    assert_eq!(
        r,
        Report {
            accepted: 0,
            rejected: 1
        }
    );
    assert!(rows(&s).is_empty());
    assert_eq!(t.rejected(t.today()).unwrap().get("undeclared"), Some(&1));
}

#[test]
fn prop_outside_its_enum_is_dropped() {
    let (t, s, _) = telemetry("ingest_enum");
    let bad = vec![
        ev("app.opened", json!({ "platform": "toaster" })),
        ev("app.opened", json!({ "platform": "Linux" })),
        ev("app.opened", json!({ "platform": 3 })),
        ev("app.opened", json!({ "note": "free text" })),
        ev("project.exported", json!({ "pages": 501 })),
        ev("project.exported", json!({ "pages": "12" })),
        ev("project.exported", json!({ "pages": 1.5 })),
    ];
    let n = bad.len();
    let r = t.ingest(&batch(NOCTURNE_A, bad)).unwrap();
    assert_eq!(
        r,
        Report {
            accepted: 0,
            rejected: n
        }
    );
    assert!(rows(&s).is_empty());
    assert_eq!(
        t.rejected(t.today()).unwrap().get("bad_prop"),
        Some(&(n as i64))
    );
}

#[test]
fn omitted_props_and_bounded_ints_are_kept() {
    let (t, s, _) = telemetry("ingest_int");
    let ok = vec![
        ev("project.exported", json!({ "pages": 500, "format": "pdf" })),
        ev("settings.theme", json!({})),
    ];
    assert_eq!(t.ingest(&batch(NOCTURNE_A, ok)).unwrap().accepted, 2);
    assert_eq!(rows(&s).len(), 2);
}

#[test]
fn bad_install_id_or_oversized_batch_refuses_the_whole_batch() {
    let (t, s, _) = telemetry("ingest_refuse");
    let one = || vec![ev("settings.theme", json!({ "theme": "dark" }))];
    for id in [
        "short",
        "has space in it, nocturne",
        &"x".repeat(65),
        "192.168.0.1-nocturne-install",
    ] {
        assert!(
            matches!(t.ingest(&batch(id, one())), Err(Error::Bad("install_id"))),
            "{id}"
        );
    }
    let many = (0..101).map(|_| one().remove(0)).collect();
    assert!(matches!(
        t.ingest(&batch(NOCTURNE_A, many)),
        Err(Error::Bad(_))
    ));
    assert!(rows(&s).is_empty());
}
