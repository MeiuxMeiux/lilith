//! TEST-ONLY browser + discoverable ES256 authenticator, "none" attestation (the stock
//! webauthn-authenticator-rs soft tokens hold no resident keys). Throwaway keys from labels.
//! Compiled only under `cfg(test)` or the off-by-default `testkit` feature, which other
//! crates enable from `[dev-dependencies]` only: never in a release build.

use std::collections::BTreeMap;

use p256::ecdsa::{signature::Signer, Signature, SigningKey};
use serde_cbor_2::Value;
use serde_json::json;
use sha2::{Digest, Sha256};

use super::{
    CreationChallengeResponse, PublicKeyCredential, RegisterPublicKeyCredential,
    RequestChallengeResponse,
};

#[derive(Debug)]
pub struct SoftKey {
    sk: SigningKey,
    cred_id: Vec<u8>,
    handle: Vec<u8>,
    rp_id: String,
    counter: u32,
    /// Origin the "browser" reports in clientDataJSON.
    pub origin: String,
    /// Whether the authenticator claims user verification (UV flag).
    pub uv: bool,
    /// COSE algorithm id written into the public key (to test RS256 refusal).
    pub alg: i64,
}

fn sha(b: &[u8]) -> Vec<u8> {
    Sha256::digest(b).to_vec()
}

impl SoftKey {
    pub fn new(label: &str, origin: &str) -> Self {
        let sk = SigningKey::from_slice(&sha(label.as_bytes())).expect("scalar");
        let cred_id = sha(format!("cred:{label}").as_bytes());
        let (handle, rp_id, origin) = (vec![], String::new(), origin.to_string());
        #[rustfmt::skip]
        return Self { sk, cred_id, handle, rp_id, counter: 0, origin, uv: true, alg: -7 };
    }

    fn client_data(&self, ty: &str, challenge: &serde_json::Value) -> Vec<u8> {
        json!({"type": ty, "challenge": challenge, "origin": self.origin, "crossOrigin": false})
            .to_string()
            .into_bytes()
    }

    fn auth_data(&self, attested: Option<Vec<u8>>) -> Vec<u8> {
        let flags =
            0x01 | if self.uv { 0x04 } else { 0 } | if attested.is_some() { 0x40 } else { 0 };
        let mut d = sha(self.rp_id.as_bytes());
        d.push(flags);
        d.extend(self.counter.to_be_bytes());
        if let Some(cose) = attested {
            d.extend([0u8; 16]);
            d.extend((self.cred_id.len() as u16).to_be_bytes());
            d.extend(&self.cred_id);
            d.extend(cose);
        }
        d
    }

    fn cose_key(&self) -> Vec<u8> {
        let pt = self.sk.verifying_key().to_sec1_point(false);
        let mut m = BTreeMap::new();
        m.insert(Value::Integer(3), Value::Integer(self.alg.into()));
        if self.alg == -257 {
            // Well-formed RSA public key shape (kty 3, n, e); never used to verify.
            let n = [vec![0xc5u8], sha(b"n").repeat(8)[1..].to_vec()].concat();
            m.insert(Value::Integer(1), Value::Integer(3));
            m.insert(Value::Integer(-1), Value::Bytes(n));
            m.insert(Value::Integer(-2), Value::Bytes(vec![1, 0, 1]));
            return serde_cbor_2::to_vec(&Value::Map(m)).expect("cbor");
        }
        m.insert(Value::Integer(1), Value::Integer(2));
        m.insert(Value::Integer(-1), Value::Integer(1));
        m.insert(
            Value::Integer(-2),
            Value::Bytes(pt.x().expect("x").to_vec()),
        );
        m.insert(
            Value::Integer(-3),
            Value::Bytes(pt.y().expect("y").to_vec()),
        );
        serde_cbor_2::to_vec(&Value::Map(m)).expect("cbor")
    }

    /// `navigator.credentials.create` against the server's options.
    pub fn register(&mut self, ccr: &CreationChallengeResponse) -> RegisterPublicKeyCredential {
        let opts = serde_json::to_value(ccr).expect("ccr");
        self.rp_id = ccr.public_key.rp.id.clone();
        self.handle = ccr.public_key.user.id.to_vec();
        let cd = self.client_data("webauthn.create", &opts["publicKey"]["challenge"]);
        let mut att = BTreeMap::new();
        att.insert(Value::Text("fmt".into()), Value::Text("none".into()));
        att.insert(Value::Text("attStmt".into()), Value::Map(BTreeMap::new()));
        att.insert(
            Value::Text("authData".into()),
            Value::Bytes(self.auth_data(Some(self.cose_key()))),
        );
        let att = serde_cbor_2::to_vec(&Value::Map(att)).expect("cbor");
        with_id(
            json!({"id": "", "rawId": b64(&self.cred_id), "type": "public-key",
            "response": {"attestationObject": b64(&att), "clientDataJSON": b64(&cd)}}),
        )
    }

    /// `navigator.credentials.get` with an empty allow list (discoverable).
    pub fn sign(&mut self, rcr: &RequestChallengeResponse) -> PublicKeyCredential {
        assert!(
            rcr.public_key.allow_credentials.is_empty(),
            "discoverable only"
        );
        let opts = serde_json::to_value(rcr).expect("rcr");
        let cd = self.client_data("webauthn.get", &opts["publicKey"]["challenge"]);
        self.counter += 1;
        let ad = self.auth_data(None);
        let sig: Signature = self.sk.sign(&[ad.clone(), sha(&cd)].concat());
        with_id(
            json!({"id": "", "rawId": b64(&self.cred_id), "type": "public-key",
            "response": {"authenticatorData": b64(&ad), "clientDataJSON": b64(&cd),
                "signature": b64(&sig.to_der().to_bytes()), "userHandle": b64(&self.handle)}}),
        )
    }
}

/// base64url (no padding), via the proto's own serializer.
fn b64(b: &[u8]) -> serde_json::Value {
    let ad = webauthn_rs_proto::AuthenticatorAssertionResponseRaw {
        authenticator_data: b.to_vec(),
        client_data_json: vec![],
        signature: vec![],
        user_handle: None,
    };
    serde_json::to_value(ad).expect("b64")["authenticatorData"].clone()
}

fn with_id<T: serde::de::DeserializeOwned>(mut v: serde_json::Value) -> T {
    v["id"] = v["rawId"].clone();
    serde_json::from_value(v).expect("credential json")
}
