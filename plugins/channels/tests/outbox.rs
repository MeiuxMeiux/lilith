//! The outbox: sealed rows, delivery through the worker, the degraded text a plain
//! platform receives.

use crate::common;

use common::{msg, rig, worker};
use lilith_plugin_channels::*;

#[test]
fn enqueue_seals_recipient_and_body_and_refuses_empty() {
    let r = rig();
    r.outbox
        .enqueue(&msg("Your Nocturne order shipped"))
        .unwrap();
    let raw: Vec<(Vec<u8>, Vec<u8>)> = r
        .store
        .read(|c| c.all("SELECT to_sealed, body_sealed FROM channels_outbox", []))
        .unwrap();
    let all = [raw[0].0.clone(), raw[0].1.clone()].concat();
    let text = String::from_utf8_lossy(&all);
    assert!(
        !text.contains("+15550100") && !text.contains("shipped"),
        "stored in the clear"
    );
    for bad in [
        Msg {
            reply: Reply::default(),
            ..msg("")
        },
        Msg {
            channel: String::new(),
            ..msg("x")
        },
        Msg {
            to: Peer {
                id: String::new(),
                group: false,
            },
            ..msg("x")
        },
        Msg {
            delay_ms: -1,
            ..msg("x")
        },
    ] {
        assert!(matches!(r.outbox.enqueue(&bad), Err(Error::Invalid(_))));
    }
    assert_eq!(r.outbox.rows().unwrap().len(), 1);
}

#[test]
fn worker_delivers_degraded_for_the_adapter_caps() {
    let r = rig();
    let id = r.outbox.enqueue(&msg("Ready to *ship*?")).unwrap();
    let (w, lb) = worker(&r, Caps::default());
    assert_eq!(
        w.step(10).unwrap(),
        Stepped {
            sent: 1,
            ..Stepped::default()
        }
    );
    let got = lb.delivered();
    assert_eq!(
        got[0].text,
        "Ready to ship?\n1. Yes\n2. No\nReply with a number."
    );
    assert_eq!(got[0].to.id, "+15550100");
    assert_eq!(got[0].idem_key, format!("{id}:0"));
    let row = &r.outbox.rows().unwrap()[0];
    assert_eq!(
        (
            row.status.as_str(),
            row.parts_sent,
            row.external_id.as_str()
        ),
        ("sent", 1, "loop-1")
    );
    assert_eq!(
        w.step(10).unwrap(),
        Stepped::default(),
        "a sent row never goes again"
    );
}
