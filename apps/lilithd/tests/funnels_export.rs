//! NIGHT-LILITH-08 at the host: the owner's lead export answers 401 `step_up_required`
//! until a passkey step-up, then 200 CSV with the full (vault-opened) address and one
//! address-free `funnels.leads.export` audit row; an editor is 403.
#![cfg(all(feature = "funnels", feature = "mail"))]

#[allow(dead_code)] // shared kit: this test uses part of it
mod funnels_kit;

use funnels_kit::{count, form, hidden, req, site};

const URL: &str = "/p/funnels/admin/launch/leads/export";

#[tokio::test]
async fn export_needs_a_fresh_step_up_then_answers_csv() {
    let (r, _, _) = site();
    let c = format!("__Host-lilith-fv={:032x}", 7);
    let me = [("cookie", c.as_str())];
    let (_, _, html) = r.send(req("GET", "/p/funnels/launch/1", &me, "")).await;
    crate::rig::clocks::funnels().advance(3_000);
    let body = form(&hidden(&html), "=dawn@example.test");
    r.send(req("POST", "/p/funnels/launch/1", &me, &body)).await;
    assert_eq!(count(&r, "SELECT COUNT(*) FROM funnels_leads"), 1);

    let audited = "SELECT COUNT(*) FROM audit_log WHERE action = 'funnels.leads.export'";
    let owner = r.owner();
    let (code, res, text) = r.call("GET", URL, Some(&owner), false, None).await;
    assert_eq!(code, 401, "{text}");
    assert!(text.contains("step_up_required"), "{text}");
    assert_eq!(res.headers()["www-authenticate"], "StepUp max_age=300");
    assert_eq!(count(&r, audited), 0);

    let editor = r.editor(&owner);
    let editor = r.step_up(&editor);
    let (code, _, text) = r.call("GET", URL, Some(&editor), false, None).await;
    assert_eq!(code, 403, "{text}");

    let owner = r.step_up(&owner);
    let (code, res, text) = r.call("GET", URL, Some(&owner), false, None).await;
    assert_eq!(code, 200, "{text}");
    assert!(res.headers()["content-type"]
        .to_str()
        .unwrap()
        .starts_with("text/csv"));
    assert_eq!(res.headers()["cache-control"], "no-store");
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("address,status,consent,day"));
    let row = lines.next().unwrap();
    assert!(
        row.starts_with("\"'=dawn@example.test\",\"new\","),
        "{text}"
    );
    assert_eq!(count(&r, audited), 1);
    let leak = "SELECT COUNT(*) FROM audit_log WHERE action = 'funnels.leads.export' \
                AND (data LIKE '%dawn%' OR target LIKE '%dawn%')";
    assert_eq!(count(&r, leak), 0, "address-free");
    let shaped = "SELECT COUNT(*) FROM audit_log WHERE action = 'funnels.leads.export' \
                  AND data LIKE '%\"funnel\":\"launch\"%' AND data LIKE '%\"rows\":1%'";
    assert_eq!(count(&r, shaped), 1);
}
