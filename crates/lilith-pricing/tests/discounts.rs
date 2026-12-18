//! W5-01a: coupon kinds, stacking groups, client cap, labour floor, trim order.
use crate::common;
use common::{adj, identity, open_policy, q, req};
use lilith_pricing::{codes, quote, Coupon, CouponKind, Policy};

type Lines<'a> = &'a [(&'a str, u32, &'a [&'a str])];
const CART: Lines = &[("NOC-THEME", 1, &[]), ("NOC-SETUP", 1, &[])]; // 900 + 8000 labour

fn with(cap: Option<u32>, floor: u32) -> Policy {
    Policy {
        cap_bps: cap,
        labour_floor_bps: floor,
        ..open_policy()
    }
}

fn pairs(v: &[(&str, i64)]) -> Vec<(String, i64)> {
    v.iter().map(|(s, c)| (s.to_string(), *c)).collect()
}

#[test]
fn pct_coupon_rounds_half_even_per_line() {
    let mut p = open_policy();
    p.coupons.push(Coupon {
        code: "TINY".into(),
        kind: CouponKind::PctBps,
        value: 50,
        group: "staff".into(),
    });
    let lines: Lines = &[
        ("NOC-THEME", 1, &[]),
        ("NOC-THEME", 1, &[]),
        ("NOC-THEME", 3, &[]),
    ];
    // 4.5 -> 4, 4.5 -> 4, 13.5 -> 14 (an order-level round would give 22.5 -> 22 too,
    // but per line is the rule: each line's net is what moves).
    let r = q(lines, &["TINY"], &p);
    assert_eq!(adj(&r), pairs(&[("coupon:TINY", 22)]));
    let nets: Vec<i64> = r.lines.iter().map(|l| l.net_cents).collect();
    assert_eq!(nets, [896, 896, 2686]);
    let r = q(CART, &["NIGHT10"], &p);
    assert_eq!(adj(&r), pairs(&[("coupon:NIGHT10", 890)]));
    assert_eq!(r.total_cents, 8010);
}

#[test]
fn fixed_coupon_takes_lines_in_order_and_never_goes_negative() {
    let r = q(CART, &["LOYAL5"], &open_policy());
    assert_eq!(adj(&r), pairs(&[("coupon:LOYAL5", 500)]));
    assert_eq!((r.lines[0].net_cents, r.lines[1].net_cents), (400, 8000));
    let r = q(CART, &["BIG"], &open_policy());
    assert_eq!((r.total_cents, r.adjustments[0].cents), (0, 8900));
    identity(&r);
}

#[test]
fn coupon_errors() {
    let b = common::book();
    let p = open_policy();
    let e = quote(&b, &req(CART, &["NIGHT10", "NIGHT25"]), &p).expect_err("conflict");
    assert_eq!(e.code, codes::GROUP_CONFLICT);
    let e = quote(&b, &req(CART, &["NOPE"]), &p).expect_err("unknown");
    assert_eq!(e.code, codes::UNKNOWN_COUPON);
}

#[test]
fn groups_apply_in_fixed_order_whatever_the_request_order() {
    let want = pairs(&[
        ("coupon:NIGHT10", 890),
        ("coupon:LOYAL5", 500),
        ("coupon:STAFF", 3755),
    ]);
    for codes in [
        ["STAFF", "LOYAL5", "NIGHT10"],
        ["NIGHT10", "STAFF", "LOYAL5"],
    ] {
        let r = q(CART, &codes, &open_policy());
        assert_eq!(adj(&r), want);
        assert_eq!(r.total_cents, 3755);
    }
}

#[test]
fn cap_trims_last_group_first() {
    let all = ["NIGHT10", "LOYAL5", "STAFF"];
    let r = q(CART, &all, &with(Some(3000), 0));
    let want = [
        ("coupon:NIGHT10", 890),
        ("coupon:LOYAL5", 500),
        ("coupon:STAFF", 1280),
    ];
    assert_eq!(adj(&r), pairs(&want));
    assert_eq!(r.total_cents, 8900 - 2670);
    let r = q(CART, &all, &with(Some(500), 0));
    let want = [
        ("coupon:NIGHT10", 445),
        ("coupon:LOYAL5", 0),
        ("coupon:STAFF", 0),
    ];
    assert_eq!(adj(&r), pairs(&want));
    let r = q(CART, &all, &with(Some(0), 0));
    assert_eq!(r.total_cents, 8900);
    identity(&r);
}

#[test]
fn labour_floor_trims_last_group_first_on_labour_lines_only() {
    let r = q(CART, &["NIGHT10", "STAFF"], &with(None, 8500));
    assert_eq!(
        adj(&r),
        pairs(&[("coupon:NIGHT10", 890), ("coupon:STAFF", 805)])
    );
    assert_eq!((r.lines[0].net_cents, r.lines[1].net_cents), (405, 6800));
    let r = q(CART, &["NIGHT10", "STAFF"], &with(None, 9500));
    assert_eq!(
        adj(&r),
        pairs(&[("coupon:NIGHT10", 490), ("coupon:STAFF", 405)])
    );
    assert_eq!(r.lines[1].net_cents, 7600);
}

#[test]
fn combos_are_trimmed_last() {
    let lines: Lines = &[("NOC-APP", 1, &[]), ("NOC-SETUP", 1, &[])];
    let r = q(lines, &["NIGHT10"], &with(None, 9500));
    let want = [("combo:bundle-starter", 890), ("coupon:NIGHT10", 441)];
    assert_eq!(adj(&r), pairs(&want));
    let r = q(lines, &["NIGHT10"], &with(None, 10_000));
    let want = [("combo:bundle-starter", 490), ("coupon:NIGHT10", 441)];
    assert_eq!(adj(&r), pairs(&want));
    assert_eq!(r.lines[1].net_cents, 8000);
}
