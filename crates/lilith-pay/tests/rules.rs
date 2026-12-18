//! W5-02b: purchase rules. Table tests per rule incl. boundaries, stable multi-blocker
//! order, neutral blocklist message, pinned code list. Fixtures: "Nocturne".
use lilith_pay::rules::Restriction;
use lilith_pay::rules::{codes, Blocklist, CapLimit, CapTarget, CapWindow, PurchaseCap};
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

#[test]
fn code_list_is_pinned() {
    assert_eq!(
        codes::ALL,
        ["rules.blocked", "rules.region", "rules.age", "rules.cap"]
    );
}

#[test]
fn restriction_region_and_age_table() {
    let r = Restriction {
        category: "nocturne-reserve".into(),
        regions_denied: vec!["ZZ".into()],
        min_age: Some(21),
    };
    let rules = Rules {
        restrictions: vec![r],
        ..Rules::default()
    };
    // (region, age_verified, category, want)
    let table: &[(&str, Option<u8>, &str, &[&str])] = &[
        ("US", Some(21), "nocturne-reserve", &[]),
        ("US", Some(25), "nocturne-reserve", &[]),
        ("US", Some(20), "nocturne-reserve", &[codes::AGE]),
        ("US", None, "nocturne-reserve", &[codes::AGE]),
        ("ZZ", Some(21), "nocturne-reserve", &[codes::REGION]),
        ("zz", None, "nocturne-reserve", &[codes::REGION, codes::AGE]),
        ("ZZ", None, "nocturne-merch", &[]),
    ];
    for (region, age, cat, want) in table {
        let mut c = cart(vec![line("n-1", cat, 1, 500)]);
        c.buyer.region = (*region).into();
        c.buyer.age_verified = *age;
        let got: Vec<_> = check(&c, &rules, &History::default())
            .iter()
            .map(|b| b.code)
            .collect();
        assert_eq!(&got, want, "{region} {age:?} {cat}");
    }
}
#[test]
fn blocklist_is_neutral() {
    let rules = Rules {
        blocklist: Blocklist {
            buyer_ids: vec!["b-1".into()],
            email_hashes: vec!["ab12".into()],
        },
        ..Rules::default()
    };
    let by_id = cart(vec![line("n-1", "nocturne-merch", 1, 100)]);
    let mut by_mail = by_id.clone();
    by_mail.buyer.id = Some("b-2".into());
    by_mail.buyer.email_hash = Some("AB12".into());
    let a = check(&by_id, &rules, &History::default());
    let b = check(&by_mail, &rules, &History::default());
    assert_eq!(a, b, "same blocker whichever list matched");
    assert_eq!(codes_of(&a), [(codes::BLOCKED, None)]);
    let msg = a[0].message().to_lowercase();
    for leak in ["list", "email", "id", "block"] {
        assert!(!msg.contains(leak), "message leaks {leak}: {msg}");
    }
    let mut clean = by_id.clone();
    clean.buyer.id = None;
    assert!(check(&clean, &rules, &History::default()).is_empty());
}

#[test]
fn multi_blocker_order_is_stable() {
    let rules = Rules {
        caps: vec![PurchaseCap {
            window: CapWindow::PerOrder,
            target: CapTarget::Category("nocturne-reserve".into()),
            limit: CapLimit::MaxQty(1),
        }],
        restrictions: vec![
            Restriction {
                category: "nocturne-reserve".into(),
                regions_denied: vec!["ZZ".into()],
                min_age: Some(18),
            },
            Restriction {
                category: "nocturne-reserve".into(),
                regions_denied: vec!["ZZ".into()],
                min_age: None,
            },
        ],
        blocklist: Blocklist {
            buyer_ids: vec!["b-1".into()],
            email_hashes: vec![],
        },
    };
    let mut c = cart(vec![
        line("n-r1", "nocturne-reserve", 1, 100),
        line("n-m", "nocturne-merch", 1, 100),
        line("n-r2", "nocturne-reserve", 1, 100),
    ]);
    c.buyer.region = "ZZ".into();
    let want = [
        (codes::BLOCKED, None),
        (codes::REGION, Some(0)),
        (codes::AGE, Some(0)),
        (codes::REGION, Some(2)),
        (codes::AGE, Some(2)),
        (codes::CAP, Some(2)),
    ];
    for _ in 0..3 {
        assert_eq!(codes_of(&check(&c, &rules, &History::default())), want);
    }
    let mut rev = rules.clone();
    rev.restrictions.reverse();
    assert_eq!(
        codes_of(&check(&c, &rev, &History::default())),
        want,
        "rule order does not matter"
    );
}
