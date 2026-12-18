//! W5-06: concurrent `lilith spend reserve` processes against a cap that fits one: the
//! ledger's BEGIN IMMEDIATE makes exactly one succeed; the rest exit 4 (budget).
mod spend_util;
use spend_util::Product;
use std::sync::Arc;

#[test]
fn parallel_reserves_one_wins() {
    let p = Arc::new(Product::new());
    p.cap("art", "month", 40_000); // exactly one art.image_1024
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let p = Arc::clone(&p);
            std::thread::spawn(move || {
                p.run(&["spend", "reserve", "art.image_1024", "1", "--scope", "art"])
            })
        })
        .collect();
    let codes: Vec<i32> = handles
        .into_iter()
        .map(|h| h.join().expect("thread").0)
        .collect();
    assert_eq!(codes.iter().filter(|c| **c == 0).count(), 1, "{codes:?}");
    assert_eq!(codes.iter().filter(|c| **c == 4).count(), 3, "{codes:?}");
    assert_eq!(p.month("art"), (40_000, 0));
}
