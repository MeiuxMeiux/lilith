//! SEC-A17: minting an invite above `member` needs a fresh step-up.

use super::tests_rig::{rig, MIN};
use super::*;

#[test]
fn invite_above_member_needs_step_up() {
    let r = rig();
    let (_, admin, _) = r.staffed();
    let got = r
        .set
        .mint_invite(&r.store, &r.audit, admin, false, "editor", MIN);
    assert!(matches!(got, Err(Error::StepUp)), "{got:?}");
    let ok = r
        .set
        .mint_invite(&r.store, &r.audit, admin, false, "member", MIN);
    assert!(ok.is_ok(), "{ok:?}");
}
