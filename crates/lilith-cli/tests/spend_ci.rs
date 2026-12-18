//! W5-06: `lilith spend ci <minutes> --run <id>` charges ci.linux_minute once per run id,
//! even when the same run is reported twice or by racing processes.
mod spend_util;
use spend_util::Product;
use std::sync::Arc;

#[test]
fn same_run_twice_charges_once() {
    let p = Product::new();
    p.cap("ci", "month", 1_000_000);
    let (code, v) = p.run(&["spend", "ci", "10", "--run", "nocturne-41"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(
        (v["data"]["charged"].as_bool(), v["data"]["micros"].as_u64()),
        (Some(true), Some(80_000))
    );
    let (code, v) = p.run(&["spend", "ci", "10", "--run", "nocturne-41"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["data"]["charged"], false);
    assert_eq!(p.month("ci"), (0, 80_000));
    let (code, _) = p.run(&["spend", "ci", "10"]);
    assert_eq!(code, 2, "--run is required");
}

#[test]
fn racing_same_run_charges_once() {
    let p = Arc::new(Product::new());
    p.cap("ci", "month", 1_000_000);
    let hs: Vec<_> = (0..4)
        .map(|_| {
            let p = Arc::clone(&p);
            std::thread::spawn(move || p.run(&["spend", "ci", "5", "--run", "nocturne-42"]))
        })
        .collect();
    let charged = hs
        .into_iter()
        .map(|h| h.join().expect("thread"))
        .inspect(|(code, v)| assert_eq!(*code, 0, "{v}"))
        .filter(|(_, v)| v["data"]["charged"] == true)
        .count();
    assert_eq!(charged, 1);
    assert_eq!(p.month("ci"), (0, 40_000));
}

#[test]
fn zero_ci_cap_refuses() {
    let p = Product::new();
    let (code, v) = p.run(&["spend", "ci", "1", "--run", "nocturne-43"]);
    assert_eq!((code, v["error"]["code"].as_str()), (4, Some("budget")));
    assert_eq!(p.month("ci"), (0, 0));
}
