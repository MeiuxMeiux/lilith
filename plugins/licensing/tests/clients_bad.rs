//! Y16-01 the clients registry refuses bad forms and unknown ids, writing no row.

use super::clients::{form, key, svc, NAME};
use crate::common::{Fx, NOW, YEAR};
use licensing::{Error, NewClient};

#[test]
fn bad_forms_and_unknown_ids_are_refused_without_a_row() {
    let fx = Fx::new();
    let (keys, c, seen) = svc(&fx);
    let (_, typed) = key(&keys, NOW + YEAR);
    let bad = |f: &dyn Fn(&mut NewClient)| {
        let mut n = form(NAME);
        f(&mut n);
        c.create("owner", &n).unwrap_err()
    };
    assert!(matches!(bad(&|n| n.name = " ".into()), Error::Invalid(_)));
    assert!(matches!(
        bad(&|n| n.name = "x".repeat(81)),
        Error::Invalid(_)
    ));
    assert!(matches!(
        bad(&|n| n.name = typed.clone()),
        Error::Invalid(_)
    ));
    assert!(matches!(
        bad(&|n| n.keys_slot = typed.clone()),
        Error::Invalid(_)
    ));
    assert!(matches!(
        bad(&|n| n.keys_slot = "sk live/1".into()),
        Error::Invalid(_)
    ));
    assert!(matches!(
        bad(&|n| n.channel = "nightly".into()),
        Error::Invalid(_)
    ));
    assert!(matches!(
        bad(&|n| n.skin = "Bad Skin".into()),
        Error::Invalid(_)
    ));
    assert!(matches!(
        bad(&|n| n.licence = "00ff00ff00ff00ff".into()),
        Error::UnknownKey
    ));
    let e = c.edit("owner", "cl_0000000000000000", &form(NAME));
    assert!(matches!(e, Err(Error::UnknownClient)));
    assert!(matches!(c.detail("cl_nope"), Err(Error::UnknownClient)));
    assert!(c.list().unwrap().is_empty());
    assert_eq!(
        seen.lock().unwrap().len(),
        1,
        "only the key issue was audited"
    );
}
