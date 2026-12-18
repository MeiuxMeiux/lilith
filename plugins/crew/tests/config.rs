//! CREW-COV-1: settings and cert renewals. A bad or negative number falls back to the
//! seeded rule (never looser); kinds without a label use the key; a renewal keeps the old
//! expiry in `crew_cert_log` (nothing deleted); a cert for an unknown member is refused.

use crate::common;

use lilith_plugin_crew::Error;
use lilith_store::Store;

fn store(g: &common::Rig) -> Store {
    Store::open(g.dir.path().join("crew.sqlite3")).unwrap()
}

fn set(g: &common::Rig, key: &str, value: &str) {
    let q = "UPDATE crew_config SET value = ?2 WHERE key = ?1";
    store(g).write(|t| t.execute(q, (key, value))).unwrap();
}

fn count(g: &common::Rig, q: &str) -> i64 {
    store(g).read(|t| t.one::<(i64,)>(q, [])).unwrap().0
}

#[test]
fn bad_numbers_fall_back_to_the_seeded_rule() {
    let g = common::rig();
    g.run("sun", "2026-12-13", None, 0);
    for id in ["Ada", "Bo"].map(|n| g.adult(n, "2027-06-01")) {
        g.r.assign("sun", &id, "crew").unwrap();
    }
    assert_eq!(g.r.cap("sun"), Some(16), "seed: 2 adults x 8");
    set(&g, "ratio", "-3");
    set(&g, "min_adults", "lots");
    assert_eq!(
        g.r.cap("sun"),
        Some(16),
        "negative ratio and junk minimum ignored"
    );
    set(&g, "ratio", " 5 ");
    set(&g, "min_adults", "3");
    assert_eq!(g.r.cap("sun"), Some(0), "a stricter minimum applies");
    set(&g, "min_adults", "2");
    assert_eq!(g.r.cap("sun"), Some(10), "trimmed ratio applies");
}

#[test]
fn kinds_roles_and_tiers_come_from_settings() {
    let g = common::rig();
    set(&g, "kinds", "background, boat , ,first_aid:CPR");
    set(&g, "roles", "skipper,,deck");
    set(&g, "tier_junior", "Cadet");
    let v = g.r.view().unwrap();
    let kinds: Vec<(&str, &str)> = v
        .kinds
        .iter()
        .map(|k| (k.kind.as_str(), k.label.as_str()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("background", "background"),
            ("boat", "boat"),
            ("first_aid", "CPR")
        ]
    );
    assert_eq!(v.roles, ["skipper", "deck"]);
    assert_eq!(v.tiers.junior, "Cadet");
    let m = g.r.add_member("Ada", "adult", "", None).unwrap();
    assert!(g.r.add_cert(&m.id, "boat", "2027-01-01").is_ok());
    assert!(matches!(
        g.r.add_cert(&m.id, "licence", "2027-01-01"),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn renewals_log_the_old_expiry_and_unknown_members_are_refused() {
    let g = common::rig();
    let m = g.adult("Ada", "2026-12-20");
    assert_eq!(count(&g, "SELECT COUNT(*) FROM crew_cert_log"), 0);
    let a = g.r.add_cert(&m, "background", "2027-12-20").unwrap();
    let b = g.r.add_cert(&m, "background", "2028-12-20").unwrap();
    assert_eq!(a.id, b.id, "one cert per kind, renewed in place");
    let log: Vec<(String,)> = store(&g)
        .read(|t| {
            t.all(
                "SELECT expires FROM crew_cert_log ORDER BY at_ms, rowid",
                [],
            )
        })
        .unwrap();
    assert_eq!(log, [("2026-12-20".into(),), ("2027-12-20".into(),)]);
    assert_eq!(count(&g, "SELECT COUNT(*) FROM crew_certs"), 1);
    assert!(matches!(
        g.r.add_cert("nope", "background", "2027-01-01"),
        Err(Error::Unknown)
    ));
}
