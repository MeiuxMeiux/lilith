//! Status changes (card re-sync or direct) show on the next render; archive hides
//! but never deletes; a card gone from the folder keeps its row.

use crate::common;

#[test]
fn card_status_change_reflected_on_next_render() {
    let (b, clock) = common::board("roadmap-status-card");
    b.sync_cards(&common::nocturne()).unwrap();
    let page = b.page().unwrap();
    assert!(
        page.contains("<h2>Now</h2><ul><li>Nocturne offline sync</li>"),
        "{page}"
    );
    clock.advance(1000);
    let moved = common::card(
        "NOC-1",
        "# NOC-1 Nocturne offline sync\nStatus: done\nVisibility: public",
    );
    assert_eq!(b.sync_cards(std::slice::from_ref(&moved)).unwrap(), 1);
    let page = b.page().unwrap();
    assert!(
        page.contains("<h2>Shipped</h2><ul><li>Nocturne offline sync</li>"),
        "{page}"
    );
    assert!(!page.contains("<h2>Now</h2>"));
    assert_eq!(
        b.sync_cards(&[moved]).unwrap(),
        0,
        "unchanged card is a no-op"
    );
    assert!(b.feed().unwrap().to_string().contains("Status: done"));
}

#[test]
fn direct_status_change_and_archive() {
    let (b, _) = common::board("roadmap-status-direct");
    let id = b
        .request("Nocturne export to CSV", "", "member-bo")
        .unwrap();
    b.set_public(&id, true).unwrap();
    assert!(b.page().unwrap().contains("<h2>Later</h2>"));
    b.set_status(&id, lilith_plugin_roadmap::Status::Next)
        .unwrap();
    assert!(b
        .page()
        .unwrap()
        .contains("<h2>Next</h2><ul><li>Nocturne export to CSV"));
    b.set_status(&id, lilith_plugin_roadmap::Status::Archived)
        .unwrap();
    assert!(!b.page().unwrap().contains("Nocturne export"));
    assert_eq!(b.all_items().unwrap().len(), 1, "archive never deletes");
    assert!(b
        .set_status("nope", lilith_plugin_roadmap::Status::Now)
        .is_err());
}

#[test]
fn hiding_a_card_flows_through_and_missing_cards_are_kept() {
    let (b, _) = common::board("roadmap-status-hide");
    b.sync_cards(&common::nocturne()).unwrap();
    let hidden = common::card("NOC-1", "# NOC-1 Nocturne offline sync\nStatus: now");
    b.sync_cards(&[hidden]).unwrap();
    assert!(
        !b.page().unwrap().contains("Nocturne offline sync"),
        "no Visibility = private"
    );
    b.sync_cards(&[]).unwrap();
    assert_eq!(b.all_items().unwrap().len(), 3);
}
