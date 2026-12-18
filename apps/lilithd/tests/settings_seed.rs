//! settings::seed: a product's settings files become a checked, audited revision; a
//! re-seed of the same files is a no-op; `update` revises only a seeded revision; a panel
//! edit is never overwritten; bad files are refused before anything is written.

use crate::rig;

use lilithd::settings::seed::{line, merge, seed, Seeded};
use rig::rig;
use serde_json::json;

const ID: &str = "content";

#[test]
fn merge_joins_tables_and_lists_and_refuses_a_double_key() {
    let a = json!({"unconfirmed": ["a"], "identity": {"name": "N"}});
    let b = json!({"unconfirmed": ["b", "a"], "identity": {"kind": "Person"}});
    let m = merge(&[a.clone(), b]).unwrap();
    assert_eq!(m["unconfirmed"], json!(["a", "b"]));
    assert_eq!(m["identity"], json!({"name": "N", "kind": "Person"}));
    let clash = json!({"identity": {"name": "M"}});
    let e = merge(&[a, clash]).unwrap_err();
    assert!(e.contains("identity.name"), "{e}");
}

#[test]
fn seed_writes_once_updates_only_its_own_and_holds_panel_edits() {
    let r = rig();
    let st = &r.booted.state;
    let one = json!({"embed_providers": ["soundcloud"], "identity": {"name": "A"}});
    assert_eq!(seed(st, ID, &one, false), Ok(Seeded::Saved(1)));
    assert_eq!(seed(st, ID, &one, true), Ok(Seeded::Same));

    let two = json!({"embed_providers": ["soundcloud"], "identity": {"name": "B"}});
    let held = seed(st, ID, &two, false).unwrap();
    assert!(matches!(held, Seeded::Held { .. }));
    assert!(line(ID, &held).contains("--update"));
    assert_eq!(seed(st, ID, &two, true), Ok(Seeded::Saved(2)));

    // A panel save (any other author) is never overwritten, even with update.
    st.store
        .write(|c| {
            c.execute(
                "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
                 VALUES (?1, 3, '{}', 0, 'user-1')",
                [ID],
            )
        })
        .unwrap();
    let kept = seed(st, ID, &one, true).unwrap();
    assert_eq!(
        kept,
        Seeded::Held {
            by: "user-1".into()
        }
    );
    assert!(line(ID, &kept).contains("not overwritten"));
}

#[test]
fn seed_refuses_bad_values_and_unknown_plugins_without_writing() {
    let r = rig();
    let st = &r.booted.state;
    let bad = json!({"identity": {"style": "DJ"}});
    let e = seed(st, ID, &bad, false).unwrap_err();
    assert!(e.contains("identity.style"), "{e}");
    let e = seed(st, ID, &json!({"nope": 1}), false).unwrap_err();
    assert!(e.contains("unknown_setting"), "{e}");
    assert!(seed(st, "no-such-plugin", &json!({}), false).is_err());
    let n: (i64,) = st
        .store
        .read(|c| c.one("SELECT COUNT(*) FROM plugin_settings_revs", []))
        .unwrap();
    assert_eq!(n.0, 0);
}

/// A site's `settings/intake/booking.toml` passes the schema check and is saved.
#[test]
fn seed_takes_the_intake_booking_setup() {
    let r = rig();
    let v = json!({"booking": {"preset": "request-confirm", "hold_minutes": 7200,
        "lead_hours": 72, "horizon_months": 12, "max_per_day": 1, "buffer_minutes": 60}});
    let got = seed(&r.booted.state, "intake", &v, false).unwrap();
    assert!(matches!(got, Seeded::Saved(_)), "{got:?}");
}
