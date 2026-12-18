//! W5-01a: seeded property loop (no rand dependency). For random carts, coupon
//! picks, caps and floors: total identity holds, the labour floor is never crossed,
//! the cap is never exceeded, and nothing goes negative.
use crate::common;
use lilith_pricing::round::bps_of;
use lilith_pricing::{quote, LineRequest, Policy, QuoteRequest, LABOUR};

/// Tiny deterministic LCG (Knuth MMIX constants).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn random_request(rng: &mut Lcg, book: &lilith_pricing::PriceBook, p: &Policy) -> QuoteRequest {
    let n = 1 + rng.below(8) as usize;
    let lines = (0..n)
        .map(|_| {
            let item = &book.items[rng.below(book.items.len() as u64) as usize];
            let min = item.min_qty.unwrap_or(1);
            let knobs = book
                .knobs
                .get(&item.sku)
                .map(|opts| {
                    opts.iter()
                        .filter(|_| rng.below(2) == 0)
                        .map(|o| o.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            LineRequest {
                sku: item.sku.clone(),
                qty: min + rng.below(4) as u32,
                knobs,
            }
        })
        .collect();
    let mut coupons = Vec::new();
    for g in &p.group_order {
        let in_group: Vec<_> = p.coupons.iter().filter(|c| &c.group == g).collect();
        let pick = rng.below(in_group.len() as u64 + 1) as usize;
        if let Some(c) = in_group.get(pick) {
            coupons.push(c.code.clone());
        }
    }
    QuoteRequest { lines, coupons }
}

#[test]
fn invariants_hold_for_seeded_random_quotes() {
    let book = common::book();
    let base = common::policy();
    let mut rng = Lcg(0x5EED_0F0C);
    for round in 0..2_000 {
        let p = Policy {
            cap_bps: [None, Some(0), Some(rng.below(10_001) as u32)][rng.below(3) as usize],
            labour_floor_bps: rng.below(10_001) as u32,
            ..base.clone()
        };
        let r = random_request(&mut rng, &book, &p);
        let q = quote(&book, &r, &p).unwrap_or_else(|e| panic!("round {round}: {e}"));
        let off: i64 = q.adjustments.iter().map(|a| a.cents).sum();
        assert_eq!(q.total_cents, q.subtotal_cents - off, "round {round}");
        assert!(q.total_cents >= 0, "round {round}");
        assert!(q.adjustments.iter().all(|a| a.cents >= 0), "round {round}");
        if let Some(cap) = p.cap_bps {
            assert!(off <= bps_of(q.subtotal_cents, cap), "round {round}: cap");
        }
        let net_sum: i64 = q.lines.iter().map(|l| l.net_cents).sum();
        assert_eq!(net_sum, q.total_cents, "round {round}");
        for (line, req) in q.lines.iter().zip(&r.lines) {
            assert!(line.net_cents >= 0 && line.net_cents <= line.list_cents);
            let item = book.item(&req.sku).expect("sku");
            if item.category == LABOUR {
                let min = bps_of(line.list_cents, p.labour_floor_bps);
                assert!(line.net_cents >= min, "round {round}: floor crossed");
            }
        }
    }
}
