//! Comments: caps, internal ones excluded from the reporter view, events logged.
use crate::common;
use common::*;
use lilith_plugin_tickets::{Error, Reporter};

#[test]
fn reporter_view_excludes_internal_comments() {
    let b = book("comments-view");
    let id = b.create(&new_ticket()).unwrap().id;
    b.comment(&id, "staff-bo", "Thanks, looking into it.", false)
        .unwrap();
    b.comment(&id, "staff-bo", "Probably the buffer fix.", true)
        .unwrap();
    assert_eq!(b.comments(&id).unwrap().len(), 2);
    let v = b.reporter_view(&id, &ada()).unwrap();
    assert_eq!(v.comments.len(), 1);
    assert!(v.comments.iter().all(|c| !c.internal));
    let kinds: Vec<_> = b
        .events(&id)
        .unwrap()
        .into_iter()
        .map(|e| e.detail)
        .collect();
    assert!(kinds.contains(&"internal".to_string()));
}

#[test]
fn someone_else_cannot_see_the_ticket() {
    let b = book("comments-other");
    let id = b.create(&new_ticket()).unwrap().id;
    let other = Reporter::User("member-bo".into());
    assert!(matches!(
        b.reporter_view(&id, &other),
        Err(Error::NoTicket(_))
    ));
}

#[test]
fn comment_cap_is_typed() {
    let b = book("comments-cap");
    let id = b.create(&new_ticket()).unwrap().id;
    assert!(b.comment(&id, "staff-bo", &"c".repeat(4000), false).is_ok());
    assert!(matches!(
        b.comment(&id, "staff-bo", &"c".repeat(4001), false),
        Err(Error::TooLong {
            field: "comment",
            ..
        })
    ));
    assert!(matches!(
        b.comment(&id, "staff-bo", "", false),
        Err(Error::Empty { .. })
    ));
}

/// Append-only by construction: no source file updates or deletes event rows,
/// and no source file deletes anything at all.
#[test]
fn events_are_append_only_in_code() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let src = std::fs::read_to_string(&p).unwrap().to_ascii_uppercase();
            let flat = src.split_whitespace().collect::<Vec<_>>().join(" ");
            for bad in [
                "UPDATE TICKETS_EVENTS",
                "DELETE FROM",
                "REPLACE INTO",
                "INSERT OR REPLACE",
            ] {
                assert!(!flat.contains(bad), "{} has {bad}", p.display());
            }
        }
    }
}
