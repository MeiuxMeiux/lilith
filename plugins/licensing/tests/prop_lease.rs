//! Q13-02f: lease parsing and verification under random input. Only a lease signed by
//! the embedded public key, for this product, inside its window (+-skew, then grace)
//! verifies; everything else is a typed LeaseError, never a panic.
mod prop_gen;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use ed25519_dalek::{Signer, SigningKey};
use licensing::sign::{parse_public, public_text, sign, verify};
use licensing::{Lease, LeaseError, Status};
use prop_gen::lease::{lease, now_for, text, twist, PRODUCT};
use prop_gen::{run, Rng};

fn key(r: &mut Rng) -> SigningKey {
    SigningKey::from_bytes(&r.next().to_le_bytes().repeat(4).try_into().unwrap())
}

/// Independent window oracle in i128 (no saturation games).
fn oracle(l: &Lease, now: i64) -> Result<Status, LeaseError> {
    let (now, skew, day) = (now as i128, 600i128, 86_400i128);
    let expires = l.expires as i128;
    let grace_end = expires + l.grace_days as i128 * day;
    if now + skew < l.issued as i128 {
        Err(LeaseError::NotYet)
    } else if now <= expires + skew {
        Ok(Status::Active)
    } else if now <= grace_end + skew {
        Ok(Status::Grace)
    } else {
        Err(LeaseError::Expired)
    }
}

/// The product check comes before the clock.
fn expect(l: &Lease, now: i64) -> Result<Status, LeaseError> {
    if l.product != PRODUCT {
        return Err(LeaseError::Product);
    }
    oracle(l, now)
}

#[test]
fn signed_leases_verify_exactly_inside_their_window() {
    let ok = AtomicUsize::new(0);
    run("lease window", |r| {
        let (k, l) = (key(r), lease(r));
        let pk = parse_public(&public_text(&k.verifying_key())).map_err(|e| e.to_string())?;
        let body = l.canonical();
        if Lease::from_canonical(&body).as_ref() != Ok(&l) {
            return Err(format!("canonical does not round-trip: {body:?}"));
        }
        let now = now_for(r, &l);
        let got = verify(&pk, PRODUCT, &sign(&k, &l), now);
        let want = expect(&l, now);
        if got.clone().map(|(_, s)| s) != want || got.as_ref().is_ok_and(|(g, _)| g != &l) {
            return Err(format!("now {now} lease {l:?}: got {got:?}, want {want:?}"));
        }
        if got.is_ok() {
            ok.fetch_add(1, Relaxed);
        }
        let other = key(r);
        match verify(&other.verifying_key(), PRODUCT, &sign(&k, &l), now) {
            Err(LeaseError::Signature) => Ok(()),
            x => Err(format!("wrong key: {x:?}")),
        }
    });
    assert!(
        ok.into_inner() > 0,
        "no lease ever verified: generator too narrow"
    );
}

#[test]
fn one_flipped_byte_never_verifies_a_different_lease() {
    let same = AtomicUsize::new(0);
    run("lease flip", |r| {
        let (k, mut l) = (key(r), lease(r));
        l.product = PRODUCT.into();
        let mut b = sign(&k, &l).into_bytes();
        let i = r.below(b.len());
        b[i] ^= 1 + r.below(255) as u8;
        let t = String::from_utf8_lossy(&b);
        match verify(&k.verifying_key(), PRODUCT, &t, l.issued) {
            Ok((got, _)) if got != l => Err(format!("byte {i}: verified {got:?}")),
            Ok(_) => Ok(_ = same.fetch_add(1, Relaxed)),
            Err(_) => Ok(()),
        }
    });
    eprintln!(
        "lease flip: {} flips verified the same lease (hex case)",
        same.into_inner()
    );
}

#[test]
fn signed_non_canonical_bodies_are_malformed() {
    run("lease twist", |r| {
        let (k, mut l) = (key(r), lease(r));
        l.product = PRODUCT.into();
        let (body, what) = twist(r, &l);
        let sig: String = k
            .sign(body.as_bytes())
            .to_bytes()
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect();
        match verify(
            &k.verifying_key(),
            PRODUCT,
            &format!("{body}\nsig:{sig}"),
            l.issued,
        ) {
            Err(LeaseError::Malformed) => Ok(()),
            x => Err(format!("{what}: {body:?} -> {x:?}")),
        }
    });
}

#[test]
fn random_text_and_keys_are_typed_errors() {
    run("lease junk", |r| {
        let k = key(r);
        let junk: String = match r.below(64) {
            0 => String::from_utf8_lossy(
                &(0..r.below(300))
                    .map(|_| r.next() as u8)
                    .collect::<Vec<_>>(),
            )
            .into(),
            1 => format!("{}\nsig:{}", text(r), "ab".repeat(r.below(70))),
            2..=62 => (0..r.below(200))
                .map(|_| *r.pick(&['A', 'z', '0', '+', '/', '=', '\n']))
                .collect(),
            _ => format!("{}\nsig:{}", "x".repeat(1 << 20), "0".repeat(128)),
        };
        match verify(&k.verifying_key(), PRODUCT, &junk, 0) {
            Err(LeaseError::Malformed | LeaseError::Signature) => {}
            x => return Err(format!("{junk:?}: {x:?}")),
        }
        let pk = format!(
            "{}{}",
            r.pick(&["ed25519:", "", "ED25519:", " ed25519:"]),
            text(r)
        );
        match parse_public(&pk) {
            Err(LeaseError::Malformed) => Ok(()),
            x => Err(format!("public {pk:?}: {x:?}")),
        }
    });
}
