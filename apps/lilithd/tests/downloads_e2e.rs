//! BETA-UPD-E2E: publish a signed manifest to lilithd's feed (admin route, step-up), then
//! drive lilith-update against the served bytes (in-process router, no socket, no outside
//! host). The signing key is EPHEMERAL: made in memory per run, never written; only its
//! public half goes into the temp data dir's release-keys.pub.

use crate::rig;

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use ed25519_dalek::{Signer, SigningKey};
use lilith_update::{verify, Error, SIG_PREFIX};
use rig::{parse, rig, Rig};
use sha2::{Digest, Sha256};

const URL: &str = "/admin/api/downloads/releases/stable";
const BYTES: &[u8] = b"nocturne installer bytes";

fn ephemeral() -> SigningKey {
    let mut h = Sha256::new();
    for i in 0..4u8 {
        h.update(RandomState::new().hash_one(i).to_le_bytes());
    }
    SigningKey::from_bytes(&h.finalize().into())
}

fn now() -> i64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    t.unwrap().as_secs() as i64
}

fn manifest(v: &str) -> String {
    let sum: String = Sha256::digest(BYTES)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let (at, until, n) = (now() - 60, now() + 86_400, BYTES.len());
    format!(
        r#"{{"channel":"stable","version":"{v}","released":{at},"expires":{until},"assets":[{{"os":"linux","arch":"x86_64","url":"https://dl.nocturne.example/{v}/nocturne.AppImage","sha256":"{sum}","size":{n}}}]}}"#
    )
}

fn body(k: &SigningKey, raw: &str) -> String {
    let sig = B64.encode(k.sign(format!("{SIG_PREFIX}{raw}").as_bytes()).to_bytes());
    serde_json::json!({ "manifest": raw, "sig": sig }).to_string()
}

fn keys_file(r: &Rig, k: &SigningKey) {
    let dir = r.booted.state.data.join("downloads");
    std::fs::create_dir_all(&dir).unwrap();
    let public = B64.encode(k.verifying_key().to_bytes());
    std::fs::write(dir.join("release-keys.pub"), format!("{public}\n")).unwrap();
}

/// What the client sees: the served manifest + sig, verified against `k`.
async fn client(r: &Rig, k: &SigningKey, running: &str) -> Result<String, Error> {
    let get = |f: &'static str| r.call("GET", f, None, false, None);
    let (c1, _, raw) = get("/downloads/stable/manifest.json").await;
    let (c2, _, sig) = get("/downloads/stable/manifest.json.sig").await;
    assert_eq!((c1, c2), (200, 200));
    let keys = [k.verifying_key()];
    let m = verify(raw.as_bytes(), sig.as_bytes(), &keys, "stable", now())?;
    let offer = m.offer(running, "linux", "x86_64")?;
    offer.asset.check(BYTES)?;
    let truncated = &BYTES[..BYTES.len() - 1];
    assert_eq!(offer.asset.check(truncated), Err(Error::Mismatch));
    Ok(offer.version.to_string())
}

#[tokio::test]
async fn published_release_reaches_the_client_and_rollback_never_downgrades() {
    let r = rig();
    let (k, other) = (ephemeral(), ephemeral());
    let up = r.step_up(&r.owner());
    let on = Some(r#"{"rollout":true}"#);
    assert_eq!(
        r.call("PUT", "/admin/api/downloads", Some(&up), true, on)
            .await
            .0,
        200
    );
    let (rr, who) = (&r, &up);
    let post = |b: String| async move { rr.call("POST", URL, Some(who), true, Some(&b)).await };
    // No key configured: publish is refused and the feed is off.
    let (code, _, e) = post(body(&k, &manifest("v1.1.0"))).await;
    assert_eq!(
        (code, parse(&e)["error"].as_str()),
        (409, Some("no_release_keys"))
    );
    let (code, _, _) = r
        .call("GET", "/downloads/stable/manifest.json", None, false, None)
        .await;
    assert_eq!(code, 404);
    keys_file(&r, &k);
    // Wrong key and a body that no longer matches its sig are refused at publish.
    let raw = manifest("v1.1.0");
    let tampered = body(&k, &raw).replace("v1.1.0", "v1.9.0");
    for bad in [body(&other, &raw), tampered] {
        let (code, _, e) = post(bad).await;
        assert_eq!(
            (code, parse(&e)["error"].as_str()),
            (422, Some("signature"))
        );
    }
    for v in ["v1.1.0", "v1.2.0"] {
        assert_eq!(post(body(&k, &manifest(v))).await.0, 200, "{v}");
    }
    assert_eq!(client(&r, &k, "v1.1.0").await.as_deref(), Ok("v1.2.0"));
    assert_eq!(client(&r, &other, "v1.1.0").await, Err(Error::Signature));
    assert_eq!(client(&r, &k, "v1.2.0").await, Err(Error::NotNewer));
    assert_eq!(
        client(&r, &k, "v1.3.0").await,
        Err(Error::NotNewer),
        "downgrade"
    );
    // Rollback pointer: the feed serves v1.1.0 again; a v1.2.0 install stays put.
    let back = format!("{URL}/rollback");
    assert_eq!(
        r.call("POST", &back, Some(&up), true, Some("{}")).await.0,
        200
    );
    let (_, _, served) = r
        .call("GET", "/downloads/stable/manifest.json", None, false, None)
        .await;
    assert_eq!(parse(&served)["version"], "v1.1.0", "{served}");
    assert_eq!(client(&r, &k, "v1.2.0").await, Err(Error::NotNewer));
    assert_eq!(client(&r, &k, "v1.0.0").await.as_deref(), Ok("v1.1.0"));
}

#[tokio::test]
async fn prerelease_feed_orders_like_semver() {
    let r = rig();
    let k = ephemeral();
    keys_file(&r, &k);
    let up = r.step_up(&r.owner());
    let on = Some(r#"{"rollout":true}"#);
    r.call("PUT", "/admin/api/downloads", Some(&up), true, on)
        .await;
    let b = body(&k, &manifest("v1.3.0-rc.10"));
    assert_eq!(r.call("POST", URL, Some(&up), true, Some(&b)).await.0, 200);
    assert_eq!(
        client(&r, &k, "v1.3.0-rc.9").await.as_deref(),
        Ok("v1.3.0-rc.10")
    );
    assert_eq!(client(&r, &k, "v1.3.0").await, Err(Error::NotNewer));
}
