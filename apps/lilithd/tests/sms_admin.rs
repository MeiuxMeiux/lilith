//! W5-11b sms admin on the live app (`--features sms`): `sms.manage` read live (member
//! and support 403), CSRF on writes, send-test needs a fresh step-up, state cannot be set
//! to ok by API (422), numbers masked to the last four in responses and the audit chain.
#![cfg(feature = "sms")]

use crate::rig;
use crate::sms_kit;

use rig::{parse, rig};
use sms_kit::{count, hook, member, KEY, TO};

#[tokio::test]
async fn admin_gate_csrf_step_up_manual_state_and_masking() {
    let r = rig();
    let owner = r.owner();
    r.booted.state.plugins.enable("sms").unwrap();
    let admin = member(&r, &owner, "Nocturne Admin", "admin");
    for role in ["member", "support"] {
        let w = member(&r, &owner, &format!("Nocturne {role}"), role);
        let get = r
            .call("GET", "/p/sms/admin/state", Some(&w), true, None)
            .await;
        assert_eq!(get.0, 403, "{role}");
        let set = r.call(
            "POST",
            "/p/sms/admin/state",
            Some(&w),
            true,
            Some(r#"{"state":"untested"}"#),
        );
        assert_eq!(set.await.0, 403, "{role}");
    }
    let (c, _, text) = r
        .call("GET", "/p/sms/admin/state", Some(&admin), false, None)
        .await;
    assert_eq!(
        (c, parse(&text)["state"].clone()),
        (200, "not_set_up".into())
    );
    let ok = Some(r#"{"state":"ok"}"#);
    assert_eq!(
        r.call("POST", "/p/sms/admin/state", Some(&admin), true, ok)
            .await
            .0,
        422
    );
    let un = Some(r#"{"state":"untested","reason":"wiring"}"#);
    assert_eq!(
        r.call("POST", "/p/sms/admin/state", Some(&admin), false, un)
            .await
            .0,
        403
    );
    assert_eq!(
        r.call("POST", "/p/sms/admin/state", Some(&admin), true, un)
            .await
            .0,
        200
    );
    let audit = "SELECT COUNT(*) FROM audit_log WHERE action = 'sms.state'";
    assert_eq!(count(&r, audit), 1);

    let body = format!(r#"{{"to":"{TO}"}}"#);
    let st = r
        .call(
            "POST",
            "/p/sms/admin/send-test",
            Some(&admin),
            true,
            Some(&body),
        )
        .await;
    assert_eq!(st.0, 403, "step-up: {}", st.2);
    let up = r.step_up(&admin);
    let (c, _, text) = r
        .call(
            "POST",
            "/p/sms/admin/send-test",
            Some(&up),
            true,
            Some(&body),
        )
        .await;
    assert_eq!(c, 409, "untested refuses: {text}");
    assert!(!text.contains(TO));
    let q = "SELECT target || data FROM audit_log WHERE action = 'sms.send_test'";
    let row = r
        .booted
        .state
        .store
        .read(|c| c.one::<(String,)>(q, []))
        .unwrap()
        .0;
    assert!(row.starts_with("***0042") && !row.contains(TO), "{row}");

    r.booted.vault.put("sms/hook_token", KEY).unwrap();
    r.send(hook("/hook/inbound", TO, "STOP", Some(KEY))).await;
    let (c, _, text) = r
        .call("GET", "/p/sms/admin/optouts", Some(&up), false, None)
        .await;
    assert_eq!(c, 200, "step-up rotated the token: use the new session");
    assert_eq!(parse(&text)["items"][0]["number"], "***0042");
    assert!(!text.contains(TO));
}
