//! Recovery codes: step-up to generate, each works once, hashed, replaced additively.

use super::tests_rig::{rig, MIN};
use super::*;

#[test]
fn generating_needs_a_fresh_step_up() {
    let r = rig();
    let (owner, ..) = r.staffed();
    for s in [r.session(owner, None), r.session(owner, Some(6 * MIN))] {
        let got = r.set.generate_recovery(&r.store, &r.audit, &s);
        assert!(matches!(got, Err(Error::StepUp)), "{got:?}");
    }
    assert_eq!(r.count("SELECT COUNT(*) FROM recovery_codes"), 0);
}

#[test]
fn each_code_works_exactly_once() {
    let r = rig();
    let (_, _, editor) = r.staffed();
    let s = r.session(editor, Some(0));
    let set = r.set.generate_recovery(&r.store, &r.audit, &s).unwrap();
    assert_eq!(set.codes.len(), RECOVERY_CODES);
    assert!(
        !format!("{set:?}").contains(&set.codes[0]),
        "Debug hides codes"
    );
    assert!(set
        .codes
        .iter()
        .all(|c| c.len() == 23 && c.matches('-').count() == 3));
    let first = &set.codes[0];
    assert_eq!(
        r.set.use_recovery(&r.store, &r.audit, first).unwrap(),
        editor
    );
    let again = r.set.use_recovery(&r.store, &r.audit, first);
    assert!(matches!(again, Err(Error::BadCode)), "{again:?}");
    let typed = set.codes[1].replace('-', "").to_lowercase();
    assert_eq!(
        r.set.use_recovery(&r.store, &r.audit, &typed).unwrap(),
        editor
    );
    let used = r
        .events()
        .iter()
        .filter(|e| matches!(e, Event::RecoveryUsed { .. }))
        .count();
    assert_eq!(used, 2);
}

#[test]
fn wrong_unknown_and_garbage_codes_fail_alike() {
    let r = rig();
    let (owner, ..) = r.staffed();
    let set = r
        .set
        .generate_recovery(&r.store, &r.audit, &r.session(owner, Some(0)))
        .unwrap();
    let real = set.codes[0].replace('-', "");
    let flip = if real.ends_with('0') { '1' } else { '0' };
    let wrong = format!("{}{flip}", &real[..19]);
    for bad in [wrong.as_str(), "ZZZZZ-ZZZZZ-ZZZZZ-ZZZZZ", "short", ""] {
        let got = r.set.use_recovery(&r.store, &r.audit, bad);
        assert!(matches!(got, Err(Error::BadCode)), "{bad}: {got:?}");
    }
    assert_eq!(
        r.set.use_recovery(&r.store, &r.audit, &real).unwrap(),
        owner
    );
}

#[test]
fn codes_are_never_stored_or_audited_in_plaintext() {
    let r = rig();
    let (owner, ..) = r.staffed();
    let set = r
        .set
        .generate_recovery(&r.store, &r.audit, &r.session(owner, Some(0)))
        .unwrap();
    r.set
        .use_recovery(&r.store, &r.audit, &set.codes[0])
        .unwrap();
    let rows: Vec<(String, Vec<u8>, Vec<u8>)> = r
        .store
        .read(|c| c.all("SELECT selector, salt, hash FROM recovery_codes", []))
        .unwrap();
    let audit = format!("{:?}", r.events());
    for code in &set.codes {
        let plain = code.replace('-', "");
        assert!(!audit.contains(&plain) && !audit.contains(code));
        for (sel, salt, hash) in &rows {
            assert_ne!(sel, &plain);
            assert!(!String::from_utf8_lossy(hash).contains(&plain[5..]));
            assert!(!String::from_utf8_lossy(salt).contains(&plain[5..]));
        }
    }
}

#[test]
fn regenerating_replaces_the_set_additively() {
    let r = rig();
    let (owner, ..) = r.staffed();
    let s = r.session(owner, Some(0));
    let old = r.set.generate_recovery(&r.store, &r.audit, &s).unwrap();
    r.set
        .use_recovery(&r.store, &r.audit, &old.codes[0])
        .unwrap();
    let new = r.set.generate_recovery(&r.store, &r.audit, &s).unwrap();
    let got = r.set.use_recovery(&r.store, &r.audit, &old.codes[1]);
    assert!(matches!(got, Err(Error::BadCode)), "{got:?}");
    assert_eq!(
        r.count("SELECT COUNT(*) FROM recovery_codes"),
        20,
        "nothing deleted"
    );
    assert_eq!(
        r.count("SELECT COUNT(*) FROM recovery_codes WHERE replaced = 1"),
        9
    );
    let regen = r.events().into_iter().rev().find_map(|e| match e {
        Event::RecoveryGenerated { replaced, set, .. } => Some((replaced, set)),
        _ => None,
    });
    assert_eq!(regen, Some((9, new.set)));
    assert_eq!(
        r.set
            .use_recovery(&r.store, &r.audit, &new.codes[0])
            .unwrap(),
        owner
    );
}

#[path = "tests_recovery_add.rs"]
mod add;
