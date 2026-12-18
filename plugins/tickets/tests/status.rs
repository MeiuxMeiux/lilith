//! Status: the transitions table is enforced; resolved/wontfix reopen to triaged.
use crate::common;
use common::*;
use lilith_plugin_tickets::model::TRANSITIONS;
use lilith_plugin_tickets::{Error, Status};

#[test]
fn every_pair_matches_the_table() {
    for &from in Status::ALL {
        for &to in Status::ALL {
            assert_eq!(from.can_move(to), TRANSITIONS.contains(&(from, to)));
        }
        assert!(!from.can_move(from), "{from:?} -> itself");
    }
}

#[test]
fn refused_moves_are_typed_and_write_nothing() {
    let b = book("status-bad");
    let t = b.create(&new_ticket()).unwrap();
    b.set_status(&t.id, Status::Resolved, "staff-bo").unwrap();
    for to in [
        Status::New,
        Status::InProgress,
        Status::Wontfix,
        Status::Resolved,
    ] {
        assert!(matches!(
            b.set_status(&t.id, to, "staff-bo"),
            Err(Error::BadTransition {
                from: Status::Resolved,
                ..
            })
        ));
    }
    assert_eq!(b.get(&t.id).unwrap().status, Status::Resolved);
    assert_eq!(b.events(&t.id).unwrap().len(), 2, "created + one status");
}

#[test]
fn reopen_path_goes_through_triaged() {
    let b = book("status-reopen");
    let id = b.create(&new_ticket()).unwrap().id;
    for to in [
        Status::Triaged,
        Status::InProgress,
        Status::Resolved,
        Status::Triaged,
    ] {
        assert_eq!(b.set_status(&id, to, "staff-bo").unwrap().status, to);
    }
    b.set_status(&id, Status::Wontfix, "staff-bo").unwrap();
    b.set_status(&id, Status::Triaged, "staff-bo").unwrap();
    let ev = b.events(&id).unwrap();
    assert_eq!(ev.last().unwrap().detail, "wontfix->triaged");
}

#[test]
fn hide_is_wontfix_plus_flag_and_never_deletes() {
    let b = book("status-hide");
    let id = b.create(&new_ticket()).unwrap().id;
    let t = b.hide(&id, "mod-cy").unwrap();
    assert!(t.hidden);
    assert_eq!(t.status, Status::Wontfix);
    assert!(b.list(false).unwrap().is_empty());
    assert_eq!(b.list(true).unwrap().len(), 1);
    assert_eq!(b.get(&id).unwrap().id, id, "still there");
    assert!(!b.unhide(&id, "mod-cy").unwrap().hidden);
}

#[test]
fn unknown_ticket_is_typed() {
    let b = book("status-none");
    assert!(matches!(
        b.set_status("nope", Status::Triaged, "x"),
        Err(Error::NoTicket(_))
    ));
}

#[test]
fn summaries_filter_and_count() {
    use lilith_plugin_tickets::{Filter, Kind};
    let b = book("status-summary");
    let a = b.create(&new_ticket()).unwrap().id;
    let mut idea = new_ticket();
    idea.kind = Kind::Idea;
    idea.title = "Nocturne 100%_dark theme".into();
    let i = b.create(&idea).unwrap().id;
    b.comment(&a, "staff-bo", "seen", true).unwrap();
    let all = b.summaries(&Filter::default()).unwrap();
    assert_eq!(all.iter().map(|s| s.number).collect::<Vec<_>>(), [2, 1]);
    assert_eq!((all[1].comments, all[1].shots), (1, 0));
    let f = Filter {
        kind: Some(Kind::Idea),
        ..Filter::default()
    };
    assert_eq!(b.summaries(&f).unwrap()[0].id, i);
    let f = Filter {
        q: Some("0%_d".into()),
        ..Filter::default()
    };
    assert_eq!(b.summaries(&f).unwrap().len(), 1, "literal LIKE");
    let f = Filter {
        q: Some("%".into()),
        status: Some(Status::New),
        ..Filter::default()
    };
    assert_eq!(b.summaries(&f).unwrap().len(), 1);
    b.hide(&i, "mod-cy").unwrap();
    assert_eq!(b.summaries(&Filter::default()).unwrap().len(), 1);
    assert_eq!(
        Error::BadTransition {
            from: Status::New,
            to: Status::New
        }
        .code(),
        "bad_transition"
    );
}
