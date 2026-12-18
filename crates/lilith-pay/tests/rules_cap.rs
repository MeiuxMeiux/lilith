//! W5-02b: purchase caps. Reaching a cap passes, one unit or cent over fails;
//! per-buyer-day adds caller-supplied history. Fixtures: "Nocturne".
use lilith_pay::rules::{codes, CapLimit, CapTarget, CapWindow, PurchaseCap};
use lilith_pay::{check, Blocker, Buyer, Cart, History, Line, Rules};

fn line(sku: &str, category: &str, qty: u32, cents: i64) -> Line {
    Line {
        sku: sku.into(),
        category: category.into(),
        qty,
        cents,
    }
}

fn cart(lines: Vec<Line>) -> Cart {
    let buyer = Buyer {
        id: Some("b-1".into()),
        region: "US".into(),
        ..Buyer::default()
    };
    Cart { lines, buyer }
}

fn codes_of(b: &[Blocker]) -> Vec<(&'static str, Option<usize>)> {
    b.iter().map(|b| (b.code, b.line)).collect()
}

fn cap(window: CapWindow, target: CapTarget, limit: CapLimit) -> Rules {
    Rules {
        caps: vec![PurchaseCap {
            window,
            target,
            limit,
        }],
        ..Rules::default()
    }
}

#[test]
fn cap_boundaries_table() {
    let sku = || CapTarget::Sku("n-tee".into());
    let cat = || CapTarget::Category("nocturne-merch".into());
    let order = CapWindow::PerOrder;
    // (rules, cart lines, blocked?)
    let table: Vec<(Rules, Vec<Line>, Option<usize>)> = vec![
        (
            cap(order, sku(), CapLimit::MaxQty(3)),
            vec![line("n-tee", "nocturne-merch", 3, 900)],
            None,
        ),
        (
            cap(order, sku(), CapLimit::MaxQty(3)),
            vec![line("n-tee", "nocturne-merch", 4, 900)],
            Some(0),
        ),
        (
            cap(order, cat(), CapLimit::MaxCents(2000)),
            vec![
                line("n-tee", "nocturne-merch", 1, 1000),
                line("n-cap", "nocturne-merch", 1, 1000),
            ],
            None,
        ),
        (
            cap(order, cat(), CapLimit::MaxCents(2000)),
            vec![
                line("n-tee", "nocturne-merch", 1, 1000),
                line("n-cap", "nocturne-merch", 1, 1001),
            ],
            Some(1),
        ),
        (
            cap(order, cat(), CapLimit::MaxQty(1)),
            vec![line("n-pin", "nocturne-other", 9, 1)],
            None,
        ),
        (
            cap(order, sku(), CapLimit::MaxCents(i64::MAX)),
            vec![line("n-tee", "nocturne-merch", u32::MAX, i64::MAX)],
            Some(0),
        ),
    ];
    for (i, (rules, lines, want)) in table.into_iter().enumerate() {
        let got = check(&cart(lines), &rules, &History::default());
        let want: Vec<_> = want.map(|l| (codes::CAP, Some(l))).into_iter().collect();
        assert_eq!(codes_of(&got), want, "row {i}");
    }
}

#[test]
fn per_buyer_day_counts_history() {
    let rules = cap(
        CapWindow::PerBuyerDay,
        CapTarget::Sku("n-tee".into()),
        CapLimit::MaxQty(5),
    );
    let hist = |q| History {
        lines: vec![line("n-tee", "nocturne-merch", q, 900)],
    };
    let c = cart(vec![line("n-tee", "nocturne-merch", 2, 900)]);
    assert!(
        check(&c, &rules, &hist(3)).is_empty(),
        "3 + 2 = 5 reaches the cap"
    );
    assert_eq!(
        codes_of(&check(&c, &rules, &hist(4))),
        [(codes::CAP, Some(0))]
    );
    let order = cap(
        CapWindow::PerOrder,
        CapTarget::Sku("n-tee".into()),
        CapLimit::MaxQty(5),
    );
    assert!(
        check(&c, &order, &hist(4)).is_empty(),
        "per-order ignores history"
    );
}
