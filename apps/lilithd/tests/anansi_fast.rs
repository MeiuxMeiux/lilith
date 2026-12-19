#![cfg(feature = "mail")]
//! W3-06c: a submit faster than the policy's `min_ms` is a bot's speed: the same success,
//! nothing stored. Its own [[test]] binary (Cargo.toml) so no other test moves the
//! process-wide anansi clock between its GET and POST (it flaked inside `it`).

mod anansi_kit;
mod rig;

use anansi_kit::{form, post, rig, rows, with};
use lilith_plugin_mail::lists::form::{SUBSCRIBED_BODY, SUBSCRIBED_TYPE};

#[tokio::test]
async fn a_too_fast_submit_answers_a_fake_success() {
    let r = rig();
    let peer = "203.0.113.40";
    let fields = with(form(&r, peer).await, "email", "reader@nocturne.test");
    let (code, ct, body) = post(&r, peer, None, &fields).await;
    assert_eq!(
        (code, ct.as_str(), body.as_str()),
        (200, SUBSCRIBED_TYPE, SUBSCRIBED_BODY)
    );
    assert_eq!(rows(&r), (0, 0, 0), "a trap keeps nothing");
}
