//! BETA-UPD-E2E: Hermes end to end through the egress seam (replay mode, no network).
//! A feed is published as egress fixtures signed by an EPHEMERAL key made in memory per
//! run (never written anywhere); the client fetches manifest + sig + asset via egress,
//! verifies, checks size + sha256, and stages to a `.part` file, then the final name.
mod e2e_kit;

use e2e_kit::{ephemeral, feed, manifest, scratch, sign, staged, update, BYTES};
use lilith_egress::Egress;
use lilith_update::{Error, VerifyingKey};

#[tokio::test]
async fn signed_release_is_verified_checked_and_staged() {
    let k = ephemeral();
    assert_ne!(k.to_bytes(), ephemeral().to_bytes(), "a new key per call");
    let raw = manifest("v1.2.0");
    let e = feed("ok", &raw, &sign(&k, &raw), BYTES);
    let profile = scratch("ok-profile");
    let path = update(&e, &[k.verifying_key()], "v1.1.0", &profile)
        .await
        .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), BYTES);
    assert_eq!(path.parent().unwrap().file_name().unwrap(), "v1.2.0");
    assert_eq!(
        std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
        1,
        "no .part left"
    );
}

#[tokio::test]
async fn every_refusal_stages_nothing() {
    let (k, other) = (ephemeral(), ephemeral());
    let keys = [k.verifying_key()];
    let raw = manifest("v1.2.0");
    let good = sign(&k, &raw);
    let flipped = String::from_utf8(raw.clone()).unwrap();
    let flipped = flipped
        .replace("\"rollout\":100", "\"rollout\":99")
        .into_bytes();
    assert_ne!(flipped, raw);
    let cases: [(&str, Egress, &[VerifyingKey], &str, Error); 6] = [
        (
            "badsig",
            feed("badsig", &flipped, &good, BYTES),
            &keys,
            "v1.1.0",
            Error::Signature,
        ),
        (
            "wrongkey",
            feed("wrongkey", &raw, &sign(&other, &raw), BYTES),
            &keys,
            "v1.1.0",
            Error::Signature,
        ),
        (
            "downgrade",
            feed("downgrade", &raw, &good, BYTES),
            &keys,
            "v1.3.0",
            Error::NotNewer,
        ),
        (
            "same",
            feed("same", &raw, &good, BYTES),
            &keys,
            "v1.2.0",
            Error::NotNewer,
        ),
        (
            "truncated",
            feed("truncated", &raw, &good, &BYTES[..BYTES.len() - 1]),
            &keys,
            "v1.1.0",
            Error::Mismatch,
        ),
        (
            "nokey",
            feed("nokey", &raw, &good, BYTES),
            &[],
            "v1.1.0",
            Error::NoKeys,
        ),
    ];
    for (why, e, keys, running, want) in cases {
        let profile = scratch(why);
        assert_eq!(
            update(&e, keys, running, &profile).await,
            Err(want),
            "{why}"
        );
        assert_eq!(staged(&profile), 0, "{why}: nothing staged");
    }
}

#[tokio::test]
async fn prerelease_order_and_rolled_back_feed() {
    let k = ephemeral();
    let keys = [k.verifying_key()];
    let rc10 = manifest("v1.3.0-rc.10");
    let e = feed("rc", &rc10, &sign(&k, &rc10), BYTES);
    let p = scratch("rc-profile");
    assert!(
        update(&e, &keys, "v1.3.0-rc.9", &p).await.is_ok(),
        "rc.9 -> rc.10 is newer"
    );
    let p = scratch("rc-final");
    assert_eq!(update(&e, &keys, "v1.3.0", &p).await, Err(Error::NotNewer));
    // The operator rolled the feed back to v1.1.0: a v1.2.0 install sees it, stays put.
    let old = manifest("v1.1.0");
    let e = feed("rolled", &old, &sign(&k, &old), BYTES);
    let p = scratch("rolled-profile");
    assert_eq!(update(&e, &keys, "v1.2.0", &p).await, Err(Error::NotNewer));
    assert_eq!(staged(&p), 0);
}
