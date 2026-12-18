//! Privacy by schema: no table can hold an IP, user agent, cookie, salt or visitor id,
//! and after real traffic no stored value carries one.

use crate::common;

use common::{browser, rig};
use lilith_plugin_visits::classify;
use lilith_plugin_visits::counter::step;
use lilith_plugin_visits::uniques::Uniques;

const BANNED: [&str; 9] = [
    "ip", "addr", "ua", "agent", "cookie", "salt", "visitor", "hash", "referer",
];

fn tables(c: &lilith_store::Conn<'_>) -> Vec<String> {
    let q = "SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE 'visits%'";
    c.all::<(String,)>(q, [])
        .unwrap()
        .into_iter()
        .map(|(n,)| n)
        .collect()
}

#[test]
fn no_column_can_hold_identifying_data() {
    let r = rig("visits_schema");
    r.store
        .read(|c| {
            let t = tables(c);
            assert_eq!(t.len(), 3, "{t:?}");
            for name in t {
                let cols = c.all::<(String,)>(
                    &format!("SELECT name FROM pragma_table_info('{name}')"),
                    [],
                )?;
                for (col,) in cols {
                    let parts: Vec<&str> = col.split('_').collect();
                    assert!(!BANNED.iter().any(|b| parts.contains(b)), "{name}.{col}");
                }
            }
            Ok(())
        })
        .unwrap();
}

#[test]
fn stored_values_never_carry_the_ip_ua_or_salt() {
    let r = rig("visits_values");
    let ua = "Mozilla/5.0 NocturneSecretAgent/9";
    let h = browser(&[
        ("user-agent", ua),
        ("referer", "https://news.example/a/private-path"),
    ]);
    let mut hit = classify(&axum::http::Method::GET, "/", &h, 200, "text/html").unwrap();
    hit.ip = "203.0.113.77".into();
    let mut u = Uniques::default();
    step(&r.tally, &mut u, &hit).unwrap();
    assert!(
        !format!("{u:?}").contains("salt"),
        "debug never prints the salt"
    );
    r.store
        .read(|c| {
            let rows = c.all::<(String, String, String, String)>(
                "SELECT path, ref_host, device, country FROM visits_daily",
                [],
            )?;
            let text = format!("{rows:?}");
            for bad in ["203.0.113.77", "NocturneSecretAgent", "private-path"] {
                assert!(!text.contains(bad), "{bad} in {text}");
            }
            assert!(text.contains("news.example"));
            let blobs = c.all::<(i64,)>(
                "SELECT COUNT(*) FROM visits_uniques WHERE typeof(n) <> 'integer' OR typeof(anon) <> 'integer'",
                [],
            )?;
            assert_eq!(blobs[0].0, 0);
            Ok(())
        })
        .unwrap();
}
