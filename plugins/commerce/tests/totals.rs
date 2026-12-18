//! Totals: the tax rounding table (half to even, per line, on the discounted amount),
//! discount allocation, and the identity over a seeded property loop.

use lilith_pay::Money;
use lilith_plugin_commerce::totals::compute;
use lilith_plugin_commerce::{CouponKind, Priced};

fn line(unit: i64, qty: i64, rate_bps: u32) -> Priced {
    Priced {
        unit: Money(unit),
        qty,
        rate_bps,
    }
}

#[test]
fn tax_rounding_table() {
    // (line cents, rate bps, tax): exact halves go to the even cent.
    let table: &[(i64, u32, i64)] = &[
        (100, 50, 0),      // 0.5 -> 0
        (300, 50, 2),      // 1.5 -> 2
        (500, 50, 2),      // 2.5 -> 2
        (700, 50, 4),      // 3.5 -> 4
        (2500, 825, 206),  // 206.25 -> 206
        (2502, 825, 206),  // 206.415 -> 206
        (2506, 825, 207),  // 206.745 -> 207
        (1999, 2000, 400), // 399.8 -> 400
        (1, 10_000, 1),
        (0, 825, 0),
    ];
    for &(cents, rate, tax) in table {
        let t = compute(&[line(cents, 1, rate)], None, Money(0)).unwrap();
        assert_eq!(t.tax, Money(tax), "{cents} @ {rate} bps");
    }
    // Per line, not on the sum: two 0.5-cent taxes round to 0 + 0, not 1.
    let t = compute(&[line(100, 1, 50), line(100, 1, 50)], None, Money(0)).unwrap();
    assert_eq!(t.tax, Money(0));
    // On the discounted amount: 10% off 2500 = 2250, 8.25% = 185.625 -> 186.
    let t = compute(
        &[line(2500, 1, 825)],
        Some(CouponKind::PctBps(1_000)),
        Money(0),
    )
    .unwrap();
    assert_eq!((t.discount, t.tax), (Money(250), Money(186)));
}

#[test]
fn fixed_discount_splits_exactly_and_caps_at_subtotal() {
    let lines = [line(100, 1, 0), line(100, 1, 0), line(100, 1, 0)];
    let t = compute(&lines, Some(CouponKind::FixedCents(Money(100))), Money(0)).unwrap();
    assert_eq!((t.discount, t.total), (Money(100), Money(200)));
    let t = compute(&lines, Some(CouponKind::FixedCents(Money(900))), Money(50)).unwrap();
    assert_eq!((t.discount, t.total), (Money(300), Money(50)));
}

/// xorshift64*: deterministic, no dependency.
struct Rng(u64);
impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) % n
    }
}

#[test]
fn total_identity_property() {
    let mut rng = Rng(0x4E4F_4354_5552_4E45); // "NOCTURNE"
    for _ in 0..5_000 {
        let n = 1 + rng.next(8);
        let lines: Vec<_> = (0..n)
            .map(|_| {
                let unit = i64::try_from(rng.next(100_000)).unwrap();
                let qty = 1 + i64::try_from(rng.next(20)).unwrap();
                line(unit, qty, u32::try_from(rng.next(3_001)).unwrap())
            })
            .collect();
        let coupon = match rng.next(3) {
            0 => None,
            1 => Some(CouponKind::PctBps(u32::try_from(rng.next(10_001)).unwrap())),
            _ => Some(CouponKind::FixedCents(Money(
                i64::try_from(rng.next(500_000)).unwrap(),
            ))),
        };
        let ship = Money(i64::try_from(rng.next(5_000)).unwrap());
        let t = compute(&lines, coupon, ship).unwrap();
        assert!(t.identity_holds(), "{t:?}");
        let c = |m: Money| m.cents();
        assert_eq!(
            c(t.total),
            c(t.subtotal) - c(t.discount) + c(t.tax) + c(t.shipping)
        );
        assert!(c(t.discount) <= c(t.subtotal) && c(t.tax) >= 0);
        let sub: i64 = lines.iter().map(|l| l.unit.cents() * l.qty).sum();
        assert_eq!(c(t.subtotal), sub);
    }
}
