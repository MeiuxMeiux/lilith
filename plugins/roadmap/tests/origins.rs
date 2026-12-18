//! DS-49: a request filed from another plugin's record (ticket of kind idea) links once.
use crate::common;

#[test]
fn origin_files_once_and_counts_votes() {
    let (b, _) = common::board("origins-once");
    let l = b
        .request_from(
            "tickets:01NOCTURNE",
            "Nocturne dark rider",
            "please",
            "staff-1",
        )
        .unwrap();
    assert!(l.created);
    assert_eq!((l.status.as_str(), l.public, l.votes), ("later", false, 0));
    let again = b
        .request_from("tickets:01NOCTURNE", "Other title", "", "staff-2")
        .unwrap();
    assert!(!again.created);
    assert_eq!(again.item, l.item);
    assert_eq!(b.all_items().unwrap().len(), 1);
    b.set_public(&l.item, true).unwrap();
    b.set_voting(true).unwrap();
    b.vote(&l.item, common::MEMBERS[0]).unwrap();
    let seen = b.linked("tickets:01NOCTURNE").unwrap().unwrap();
    assert_eq!((seen.public, seen.votes), (true, 1));
    assert!(b.linked("tickets:nope").unwrap().is_none());
}

#[test]
fn origin_and_title_are_checked() {
    let (b, _) = common::board("origins-bad");
    for bad in [
        "",
        "tickets",
        "tickets:",
        ":x",
        "tickets:a b",
        "tickets:<x>",
    ] {
        assert!(b.request_from(bad, "t", "", "m").is_err(), "{bad:?}");
    }
    assert!(b.request_from("tickets:1", " ", "", "m").is_err());
    assert!(b.linked("tickets:1").unwrap().is_none());
    assert!(b.all_items().unwrap().is_empty());
}
