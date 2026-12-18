//! BETA-SEC-T4: the tickets guard issues PoW (`pow_bits` 16) and a scripted anonymous post
//! with a wrong or empty `_ps`, a forged challenge or a replayed solve is refused 403 bot;
//! only the solved fields file a ticket. No `_ps` at all is held (T4b, tickets_held.rs).
#![cfg(feature = "tickets")]

use crate::tickets_kit;

use lilith_anansi::PolicySet;
use lilith_kernel::limits::solve;
use lilithd::wire::tickets_gate::tickets::bot;
use serde_json::{json, Value};
use tickets_kit::{bot_fields, post, raw_fields, report, rig};

type Fields = Vec<(String, Vec<u8>)>;

fn bot() -> (u16, Value) {
    (403, json!({ "error": "bot" }))
}

fn set(mut f: Fields, k: &str, v: &[u8]) -> Fields {
    f.retain(|(n, _)| n != k);
    f.push((k.into(), v.to_vec()));
    f.extend(report("bug"));
    f
}

#[test]
fn the_policy_row_sets_pow_bits() {
    let set = PolicySet::from_toml(bot::POLICY).unwrap();
    assert_eq!(set.routes[bot::NEW].pow_bits, bot::POW_BITS);
    assert_eq!(bot::POW_BITS, 16);
}

/// Below the smallest solving counter every decimal counter misses the 16 bits.
fn wrong(f: &Fields) -> Vec<u8> {
    let pc = &f.iter().find(|(k, _)| k == "_pc").expect("PoW issued").1;
    let n: u64 = solve(std::str::from_utf8(pc).unwrap())
        .unwrap()
        .parse()
        .unwrap();
    n.checked_sub(1)
        .map_or(b"x".to_vec(), |m| m.to_string().into_bytes())
}

#[tokio::test]
async fn no_pow_is_held_and_wrong_pow_is_403_bot() {
    let (r, _) = rig();
    let raw = raw_fields(&r).await;
    let pc = &raw.iter().find(|(k, _)| k == "_pc").unwrap().1;
    assert_eq!(
        std::str::from_utf8(pc).unwrap().split('.').nth(2),
        Some("16")
    );
    let mut none = raw.clone();
    none.extend(report("bug"));
    let held = (200, json!({ "held": true }));
    assert_eq!(
        post(&r, None, false, &none).await,
        held,
        "no _ps: held, not filed"
    );
    let raw = raw_fields(&r).await;
    let miss = set(raw.clone(), "_ps", &wrong(&raw));
    assert_eq!(post(&r, None, false, &miss).await, bot(), "wrong counter");
    let raw = raw_fields(&r).await;
    assert_eq!(
        post(&r, None, false, &set(raw, "_ps", b"")).await,
        bot(),
        "empty"
    );
}

#[tokio::test]
async fn forged_or_replayed_is_403_and_solved_is_201() {
    let (r, _) = rig();
    let forged = set(bot_fields(&r).await, "_pc", b"00.1.0.ffff");
    assert_eq!(
        post(&r, None, false, &forged).await,
        bot(),
        "forged challenge"
    );
    let mut ok = bot_fields(&r).await;
    ok.extend(report("bug"));
    let (code, v) = post(&r, None, false, &ok).await;
    assert_eq!(code, 201, "{v}");
    assert_eq!(post(&r, None, false, &ok).await, bot(), "replayed solve");
}
