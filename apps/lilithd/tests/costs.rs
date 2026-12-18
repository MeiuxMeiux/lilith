//! W1-31: GET /admin/api/costs is the read-only ledger view li-admin-costs draws:
//! this month's entries and every month cap row; settings.edit only.
use crate::rig;
use lilith_ledger::Charge;
use rig::*;

#[tokio::test]
async fn owner_reads_this_months_entries_and_caps() {
    let r = rig();
    let o = r.owner();
    let st = &r.booted.state;
    st.store
        .write(|c| {
            c.execute(
                "INSERT INTO ledger_caps (scope, period, cap_micros, set_ms, set_by)
                 VALUES ('ai.images', 'month', 5000000, 0, 'test')",
                [],
            )
        })
        .unwrap();
    let charge = Charge {
        scope: "ai.images",
        plugin: "genart",
        provider: "nocturne-images",
        units: 1,
        micros: 1_000_000,
    };
    let _hold = st.ledger.reserve(&charge).unwrap();
    let (code, _, body) = r
        .call("GET", "/admin/api/costs", Some(&o), false, None)
        .await;
    assert_eq!(code, 200, "{body}");
    let v = parse(&body);
    let month = v["month"].as_str().unwrap();
    assert!(month.len() == 7 && v["now_ms"].as_u64().unwrap() > 0, "{v}");
    let e = &v["entries"][0];
    assert_eq!(
        (e["scope"].as_str(), e["status"].as_str()),
        (Some("ai.images"), Some("held"))
    );
    assert_eq!(
        (e["month"].as_str(), e["micros"].as_u64()),
        (Some(month), Some(1_000_000))
    );
    let cap = &v["caps"][0];
    assert_eq!(
        (cap["scope"].as_str(), cap["cap_micros"].as_u64()),
        (Some("ai.images"), Some(5_000_000))
    );
    assert!(cap["seq"].is_i64() && v.get("free_tier").is_none(), "{v}");
    let ed = r.editor(&o);
    let (code, _, _) = r
        .call("GET", "/admin/api/costs", Some(&ed), false, None)
        .await;
    assert_eq!(code, 403, "editors hold no settings.edit");
    let (code, _, _) = r.call("GET", "/admin/api/costs", None, false, None).await;
    assert_eq!(code, 401);
}
