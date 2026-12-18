//! Q13-02f: pack unzip under random and hostile archives. Every archive installs or is
//! refused with a typed reason (the one its twist earns), never a panic; nothing lands
//! outside the temp root, no symlink is ever made, a refusal writes no file, and a signed
//! pack with one flipped byte is refused unless its signed content is unchanged.
mod prop_gen;
use std::collections::BTreeMap;
use std::sync::Mutex;

use lilith_kernel::packs::Reject;
use prop_gen::disk::{attempt, peak_rss_kib};
use prop_gen::packs::hostile;
use prop_gen::signed::{signed, with_sig};
use prop_gen::{run, run_div, Rng};

#[test]
fn hostile_archives_earn_their_typed_refusal() {
    let tally = Mutex::new(BTreeMap::<String, usize>::new());
    run_div("packs hostile", 4, |r| {
        let (zip, want, what) = hostile(r);
        let out = attempt(&zip, Vec::new())?.map(|_| ());
        if !want.allows(&out) {
            return Err(format!("{what}: wanted {want:?}, got {out:?}"));
        }
        let key = format!(
            "{what} -> {}",
            out.as_ref()
                .map_or_else(|e| format!("{e:?}"), |_| "ok".into())
        );
        let key = key.split(['(', '{']).next().unwrap_or_default().to_string();
        *tally.lock().unwrap().entry(key).or_default() += 1;
        Ok(())
    });
    let t = tally.into_inner().unwrap();
    eprintln!("packs hostile: {t:?}; peak rss {} KiB", peak_rss_kib());
    assert!(t.len() >= 11, "generator too narrow: {t:?}");
    assert!(peak_rss_kib() < 1 << 20, "peak rss over 1 GiB");
}

#[test]
fn random_bytes_are_refused_as_unreadable() {
    run("packs bytes", |r: &mut Rng| {
        let mut b: Vec<u8> = (0..r.below(512)).map(|_| r.next() as u8).collect();
        if r.one_in(2) {
            b.splice(
                0..0,
                r.pick(&[&b"PK\x03\x04"[..], b"PK\x05\x06", b"PK\x01\x02"])
                    .iter()
                    .copied(),
            );
        }
        match attempt(&b, Vec::new())? {
            Err(Reject::Zip(_)) => Ok(()),
            other => Err(format!("{} bytes: {other:?}", b.len())),
        }
    });
}

#[test]
fn a_flipped_byte_never_installs_different_signed_content() {
    let flips_ok = std::sync::atomic::AtomicUsize::new(0);
    run_div("packs flip", 4, |r| {
        let (files, public, key) = signed(r);
        let zip = with_sig(r, &files, &files, &key);
        let good = attempt(&zip, vec![public])?.map_err(|e| format!("clean pack: {e}"))?;
        let mut bad = zip.clone();
        let i = r.below(bad.len());
        bad[i] ^= 1 + r.below(255) as u8;
        match attempt(&bad, vec![public])? {
            Ok(d) if d != good => return Err(format!("byte {i}: installed digest {d} != {good}")),
            Ok(_) => _ = flips_ok.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            Err(_) => {}
        }
        let mut edited = files.clone();
        let f = r.below(edited.len());
        let j = r.below(edited[f].1.len());
        edited[f].1[j] ^= 1 + r.below(127) as u8;
        let resigned_by_nobody = with_sig(r, &edited, &files, &key);
        match attempt(&resigned_by_nobody, vec![public])? {
            Err(Reject::Signature(_) | Reject::Manifest(_) | Reject::UnknownType(_)) => Ok(()),
            other => Err(format!(
                "{} byte {j} edited, old sig: {other:?}",
                edited[f].0
            )),
        }
    });
    eprintln!(
        "packs flip: {} metadata-only flips installed the same digest",
        flips_ok.into_inner()
    );
}
