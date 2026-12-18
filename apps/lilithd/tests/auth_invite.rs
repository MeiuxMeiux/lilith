//! SEC-A17: an invite above `member` needs a fresh step-up. Without one the house
//! step-up refusal comes back (401 `step_up_required` + `WWW-Authenticate: StepUp`, the
//! answer the shell's stepup.js acts on); a member invite needs only the session.

use crate::rig;

use rig::{parse, rig};

const URL: &str = "/admin/api/invites";

#[tokio::test]
async fn staff_invite_needs_step_up_member_invite_does_not() {
    let r = rig();
    let o = r.owner();
    let editor = Some("{\"role\":\"editor\",\"ttl_ms\":3600000}");
    let (code, res, body) = r.call("POST", URL, Some(&o), true, editor).await;
    assert_eq!(
        (code, parse(&body)["error"].as_str()),
        (401, Some("step_up_required"))
    );
    let hint = res.headers().get("www-authenticate").unwrap();
    assert!(hint.to_str().unwrap().starts_with("StepUp"));

    let member = Some("{\"role\":\"member\",\"ttl_ms\":3600000}");
    let (code, _, body) = r.call("POST", URL, Some(&o), true, member).await;
    assert_eq!(code, 200, "{body}");

    let up = r.step_up(&o);
    let (code, _, body) = r.call("POST", URL, Some(&up), true, editor).await;
    assert_eq!(code, 200, "{body}");
    assert!(parse(&body)["token"]
        .as_str()
        .is_some_and(|t| !t.is_empty()));
}
