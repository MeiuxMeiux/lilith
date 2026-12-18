//! CHAN-MOUNT: with feature `channels` on, a message queued in the outbox is sealed at
//! rest by the vault and the per-minute tick drains it through the Loopback adapter.
//! Disabled = the kind is held, nothing is delivered and nothing deletes.
#![cfg(feature = "channels")]

use crate::rig;

use lilith_plugin_channels::{Msg, Peer, Reply};
use lilithd::wire::{self, channels};
use rig::rig;

/// Fictional recipient (product "Nocturne").
const TO: &str = "nocturne-reader-41";
const TEXT: &str = "Your Nocturne export is ready.";

fn msg() -> Msg {
    Msg {
        channel: channels::LOOPBACK.into(),
        to: Peer {
            id: TO.into(),
            group: false,
        },
        reply: Reply {
            text: TEXT.into(),
            ..Reply::default()
        },
        delay_ms: 0,
    }
}

fn raw(st: &lilithd::state::AppState) -> Vec<(Vec<u8>, Vec<u8>)> {
    let q = "SELECT to_sealed, body_sealed FROM channels_outbox ORDER BY id";
    st.store.read(|c| c.all(q, [])).unwrap()
}

#[test]
fn outbox_drains_via_loopback_on_tick() {
    let r = rig();
    let st = r.booted.state.clone();
    st.plugins.enable(channels::ID).unwrap();
    let outbox = channels::outbox(&st.store, &r.booted.wiring);
    let id = outbox.enqueue(&msg()).unwrap();

    // Sealed at rest: neither recipient nor text is stored in the clear.
    for (to, body) in raw(&st) {
        let all = [to, body].concat();
        assert!(!all.windows(TO.len()).any(|w| w == TO.as_bytes()));
        assert!(!all.windows(TEXT.len()).any(|w| w == TEXT.as_bytes()));
    }

    let now = wire::now_ms();
    let ran = wire::tick(&st.plugins, &wire::queue(&st.store), now);
    assert_eq!(ran, Ok(1), "one channels.send job ran");
    let rows = outbox.rows().unwrap();
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.id, id);
    assert_eq!(row.status, "sent", "{row:?}");
    assert_eq!((row.parts_sent, row.external_id.as_str()), (1, "loop-1"));
}

#[test]
fn disabled_channels_hold_and_deliver_nothing() {
    let r = rig();
    let st = r.booted.state.clone();
    // Not enabled: no seal ctx, so nothing can even be queued, and the tick runs nothing.
    let outbox = channels::outbox(&st.store, &r.booted.wiring);
    assert!(outbox.enqueue(&msg()).is_err());
    let ran = wire::tick(&st.plugins, &wire::queue(&st.store), wire::now_ms());
    assert_eq!(ran, Ok(0));
}
