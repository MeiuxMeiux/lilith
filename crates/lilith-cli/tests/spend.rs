//! W5-06: `lilith spend` reserve/settle/release/status and `lilith art quote` through the
//! built binary, against a temp product. The JSON envelope follows the contract.
mod spend_util;
use serde_json::Value;
use spend_util::{lilith, Product};

fn keys(v: &Value) -> Vec<&str> {
    v.as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect()
}

#[test]
fn zero_default_cap_refuses_and_holds_nothing() {
    let p = Product::new();
    let (code, v) = p.run(&["spend", "reserve", "art.image_1024", "1", "--scope", "art"]);
    assert_eq!(code, 4, "{v}");
    assert_eq!(keys(&v), ["error", "ok", "schema"]);
    assert_eq!(v["schema"], "lilith.cli/spend-reserve@1");
    assert_eq!(v["error"]["code"], "budget");
    assert!(v["error"].get("needs_human").is_none());
    assert_eq!(p.month("art"), (0, 0));
}

#[test]
fn settle_with_less_commits_actual_then_conflicts() {
    let p = Product::new();
    p.cap("art", "month", 1_000_000);
    let (code, v) = p.run(&["spend", "reserve", "art.image_1024", "3", "--scope", "art"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(keys(&v), ["data", "ok", "schema"]);
    assert_eq!(v["data"]["micros"], 120_000);
    let hold = v["data"]["hold"].as_str().expect("hold").to_string();
    assert_eq!(p.month("art"), (120_000, 0));
    let (code, v) = p.run(&["spend", "settle", &hold, "--actual", "1"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["data"]["micros"], 40_000);
    assert_eq!(p.month("art"), (0, 40_000));
    let (code, v) = p.run(&["spend", "settle", &hold]);
    assert_eq!((code, v["error"]["code"].as_str()), (6, Some("conflict")));
}

#[test]
fn release_frees_the_hold_and_bad_input_is_usage() {
    let p = Product::new();
    p.cap("mail", "month", 500_000);
    let (_, v) = p.run(&["spend", "reserve", "mail.send_1k", "2", "--scope", "mail"]);
    let hold = v["data"]["hold"].as_str().expect("hold").to_string();
    let (code, v) = p.run(&["spend", "settle", &hold, "--actual", "3"]);
    assert_eq!(code, 2, "a hold never grows: {v}");
    let (code, _) = p.run(&["spend", "release", &hold]);
    assert_eq!(code, 0);
    assert_eq!(p.month("mail"), (0, 0));
    for bad in [
        &["spend", "reserve", "art.video", "1", "--scope", "art"][..],
        &["spend", "reserve", "art.image_1024", "0", "--scope", "art"],
        &["spend", "reserve", "art.image_1024", "1"],
        &["spend", "settle", "not-a-ulid"],
        &["spend", "raise-cap", "art"],
    ] {
        let (code, v) = p.run(bad);
        assert_eq!(code, 2, "{bad:?}: {v}");
    }
}

#[test]
fn bad_price_table_is_rejected_typed() {
    let p = Product::new();
    let file = p.dir.path().join("prices.toml");
    let good = lilith_ledger::prices::DEFAULT_PRICES;
    for (bad, word) in [
        (good.replace("op_1k = 5_000", "op_1k = 0.5"), "float"),
        (good.replace("op_1k = 5_000", "op_1k = -5"), "negative"),
        (format!("{good}\nvideo_1m = 1"), "unknown price key"),
        (good.replace("op_1k = 5_000", ""), "missing"),
    ] {
        std::fs::write(&file, bad).expect("write");
        let f = file.display().to_string();
        let (code, v) = p.run(&[
            "spend",
            "reserve",
            "ci.linux_minute",
            "1",
            "--scope",
            "ci",
            "--prices",
            &f,
        ]);
        assert_eq!(code, 2, "{v}");
        let msg = v["error"]["message"].as_str().unwrap_or("");
        assert!(msg.contains(word), "{word}: {msg}");
    }
}

#[test]
fn art_quote_prices_only_and_writes_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let args: Vec<String> = ["art", "quote", "4", "--size", "512", "--json"]
        .map(String::from)
        .into();
    let (code, v) = lilith(dir.path(), &args);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["schema"], "lilith.cli/art-quote@1");
    assert_eq!(
        (v["data"]["micros"].as_u64(), v["data"]["usd"].as_str()),
        (Some(80_000), Some("0.080000"))
    );
    assert_eq!(v["data"]["generated"], false);
    assert_eq!(
        std::fs::read_dir(dir.path()).expect("dir").count(),
        0,
        "wrote a file"
    );
    let (code, _) = lilith(
        dir.path(),
        &["art", "quote", "1", "--size", "4096", "--json"].map(String::from),
    );
    assert_eq!(code, 2);
}
