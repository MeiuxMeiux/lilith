//! W5-02b: age gate. Keys are generated in-test (never const/env/file); tamper,
//! expiry, format and cookie attribute tests.
use lilith_pay::gate::{AgeGate, GateError, COOKIE, MIN_KEY};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

/// Fresh random key per call from the std per-process hasher seeds.
fn key() -> Vec<u8> {
    let mut k = Vec::with_capacity(MIN_KEY);
    while k.len() < MIN_KEY {
        let mut h = RandomState::new().build_hasher();
        h.write_usize(k.len());
        k.extend_from_slice(&h.finish().to_le_bytes());
    }
    k
}

const NOW: u64 = 1_800_000_000;

#[test]
fn sign_then_verify() {
    let k = key();
    let v = AgeGate::sign(21, NOW, 3600, &k).expect("sign");
    assert!(v.starts_with("v1.21."), "{v}");
    assert_eq!(AgeGate::verify(&v, NOW, &k), Ok(21));
    assert_eq!(AgeGate::verify(&v, NOW + 3599, &k), Ok(21));
}

#[test]
fn expiry_boundary() {
    let k = key();
    let v = AgeGate::sign(18, NOW, 60, &k).expect("sign");
    assert_eq!(AgeGate::verify(&v, NOW + 59, &k), Ok(18));
    assert_eq!(AgeGate::verify(&v, NOW + 60, &k), Err(GateError::Expired));
    let zero = AgeGate::sign(18, NOW, 0, &k).expect("sign");
    assert_eq!(AgeGate::verify(&zero, NOW, &k), Err(GateError::Expired));
    assert_eq!(
        AgeGate::sign(18, u64::MAX, 1, &k),
        Err(GateError::BadFormat)
    );
}

#[test]
fn tamper_is_bad_mac() {
    let k = key();
    let v = AgeGate::sign(18, NOW, 3600, &k).expect("sign");
    let parts: Vec<&str> = v.split('.').collect();
    let exp: u64 = parts[2].parse().expect("exp");
    let raised_age = format!("v1.21.{}.{}", parts[2], parts[3]);
    let longer = format!("v1.18.{}.{}", exp + 86_400, parts[3]);
    let mut flipped = parts[3].to_string().into_bytes();
    flipped[0] = if flipped[0] == b'0' { b'1' } else { b'0' };
    let flipped = format!(
        "v1.18.{}.{}",
        parts[2],
        String::from_utf8(flipped).expect("utf8")
    );
    for bad in [raised_age, longer, flipped] {
        assert_eq!(
            AgeGate::verify(&bad, NOW, &k),
            Err(GateError::BadMac),
            "{bad}"
        );
    }
    assert_eq!(
        AgeGate::verify(&v, NOW, &key()),
        Err(GateError::BadMac),
        "other key"
    );
    let old = AgeGate::sign(18, NOW - 7200, 60, &k).expect("sign");
    let forged = format!("{}0", &old[..old.rfind('.').expect("dot") + 1]);
    assert_eq!(AgeGate::verify(&forged, NOW, &k), Err(GateError::BadFormat));
    let mut f = old.clone().into_bytes();
    let last = f.len() - 1;
    f[last] = if f[last] == b'a' { b'b' } else { b'a' };
    let f = String::from_utf8(f).expect("utf8");
    assert_eq!(
        AgeGate::verify(&f, NOW, &k),
        Err(GateError::BadMac),
        "mac before expiry"
    );
}

#[test]
fn bad_format_table() {
    let k = key();
    let v = AgeGate::sign(18, NOW, 3600, &k).expect("sign");
    let p: Vec<&str> = v.split('.').collect();
    let (exp, mac) = (p[2], p[3]);
    let upper = mac.to_uppercase();
    let rows = [
        String::new(),
        "v1".into(),
        format!("v2.18.{exp}.{mac}"),
        format!("V1.18.{exp}.{mac}"),
        format!("v1.+18.{exp}.{mac}"),
        format!("v1.018.{exp}.{mac}"),
        format!("v1.256.{exp}.{mac}"),
        format!("v1.18.-{exp}.{mac}"),
        format!("v1.18.{exp}.{upper}"),
        format!("v1.18.{exp}.{}", &mac[1..]),
        format!("v1.18.{exp}.{mac}0"),
        format!("v1.18.{exp}.{}zz", &mac[2..]),
        format!("v1.18.{exp}.{mac}.x"),
        format!("v1..{exp}.{mac}"),
        format!("v1.18.99999999999999999999999.{mac}"),
    ];
    for bad in rows {
        assert_eq!(
            AgeGate::verify(&bad, NOW, &k),
            Err(GateError::BadFormat),
            "{bad:?}"
        );
    }
}

#[test]
fn short_key_refused() {
    let short = &key()[..MIN_KEY - 1];
    assert_eq!(AgeGate::sign(18, NOW, 60, short), Err(GateError::BadKey));
    let v = AgeGate::sign(18, NOW, 60, &key()).expect("sign");
    assert_eq!(AgeGate::verify(&v, NOW, short), Err(GateError::BadKey));
}

#[test]
fn cookie_attributes() {
    let v = AgeGate::sign(18, NOW, 900, &key()).expect("sign");
    let c = AgeGate::cookie(&v, 900);
    assert_eq!(COOKIE, "__Host-agegate");
    assert_eq!(
        c,
        format!("__Host-agegate={v}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=900")
    );
    assert!(!c.contains("Domain"), "__Host- cookies carry no Domain");
}
