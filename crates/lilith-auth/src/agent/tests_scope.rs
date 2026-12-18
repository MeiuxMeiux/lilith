//! W7-03: the closed scope list gained exactly one name, `dantalion.ingest`. It parses,
//! survives the stored encoding, and its neighbours stay unknown (no wildcard area).

use super::scope::{decode, encode};
use super::*;

#[test]
fn dantalion_ingest_is_the_one_new_scope() {
    assert_eq!(Scope::ALL.len(), 9, "closed list: a new scope needs review");
    let s = Scope::parse("dantalion.ingest").unwrap();
    assert_eq!(s, Scope::DantalionIngest);
    assert_eq!(s.perm(), "dantalion.ingest");
    let stored = encode(&[
        Scope::DantalionIngest,
        Scope::ContentView,
        Scope::DantalionIngest,
    ]);
    assert_eq!(stored, "content.view dantalion.ingest");
    assert_eq!(
        decode(&stored),
        vec![Scope::ContentView, Scope::DantalionIngest]
    );
    for near in [
        "dantalion",
        "dantalion.view",
        "dantalion.label",
        "dantalion.*",
        "dantalion.ingest ",
    ] {
        let got = Scope::parse(near);
        assert!(
            matches!(got, Err(Error::UnknownScope(_))),
            "{near}: {got:?}"
        );
    }
}
