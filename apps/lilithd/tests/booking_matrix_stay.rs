//! BK-10 part 2b: S5 (multi-day stay, turnover, overlap) and S9 (deposit off, optional,
//! required). rental-days is no preset's listed alternative yet (the setup panel cannot
//! reach it), so it is resolved by name; charter-hourly comes through lilithd's setup.
#![cfg(feature = "intake")]

mod booking_matrix_kit;
mod intake_kit;
use crate::rig;

use booking_matrix_kit::{rental_days, setup};
use lilith_plugin_intake::engine::mode::Deposit;
use lilith_plugin_intake::engine::quote::charter;
use lilith_plugin_intake::engine::rules::Rules;
use lilith_plugin_intake::engine::slots::overlaps;
use lilith_plugin_intake::engine::span::{rental, stay};
use lilith_plugin_intake::engine::zone::{local, zone};

const H: i64 = 3_600_000;

#[test]
fn s5_three_nights_turn_over_back_to_back_and_refuse_overlap() {
    let r = rental_days();
    let tz = zone("America/Los_Angeles").unwrap();
    let d = |s: &str| s.parse().unwrap();
    let (s, q) = rental(&r, &tz, d("2027-05-03"), d("2027-05-06")).unwrap();
    assert_eq!((s.nights, q.total_cents), (3, 60_000));
    assert_eq!(
        local(s.start_ms, &tz).unwrap().time().hour(),
        15,
        "check-in"
    );
    assert_eq!(local(s.end_ms, &tz).unwrap().time().hour(), 11, "check-out");
    let next = stay(&r, &tz, d("2027-05-06"), d("2027-05-08")).unwrap();
    assert!(!overlaps(
        (s.start_ms, s.end_ms),
        (next.start_ms, next.end_ms)
    ));
    let clash = stay(&r, &tz, d("2027-05-05"), d("2027-05-07")).unwrap();
    assert!(overlaps(
        (s.start_ms, s.end_ms),
        (clash.start_ms, clash.end_ms)
    ));
}

#[tokio::test]
async fn s9_deposit_off_optional_required_split_due_now_and_balance() {
    let off = setup(&["charter-hourly"]).await;
    let q = charter(&off, 0, 4 * H, 4).unwrap();
    assert_eq!(
        (q.deposit, q.deposit_cents, q.balance_cents),
        (Deposit::Off, 0, 72_000)
    );
    let opt = rental_days();
    let tz = zone("UTC").unwrap();
    let (_, q) = rental(
        &opt,
        &tz,
        "2027-05-03".parse().unwrap(),
        "2027-05-07".parse().unwrap(),
    )
    .unwrap();
    assert_eq!(
        (q.deposit, q.deposit_cents, q.balance_cents),
        (Deposit::Optional, 20_000, 60_000)
    );
    let req = off.merge(&Rules {
        deposit: Some(Deposit::Required),
        deposit_bp: Some(2500),
        ..Rules::default()
    });
    let q = charter(&req, 0, 4 * H, 4).unwrap();
    assert_eq!(
        (q.deposit, q.deposit_cents, q.balance_cents),
        (Deposit::Required, 18_000, 54_000)
    );
}
