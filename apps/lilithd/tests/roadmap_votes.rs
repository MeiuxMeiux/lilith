//! DS-61 roadmap voting over the staff API: off = 409 voting_off; on = one vote per
//! account per item (a second is a no-op), a deleted account's vote drops out of the
//! count; the switch is roadmap.manage (owner by default); private items reach managers only.
#![cfg(feature = "roadmap")]

mod roadmap_kit;

use roadmap_kit::{call, setup, user, vote_url};

#[tokio::test]
async fn voting_off_then_one_vote_per_account() {
    let (r, owner, open, shut) = setup();
    let ada = user(&r, &owner, "member", "Nocturne Ada");
    let (code, v) = call(&r, "POST", &vote_url(&open), Some(&ada), None).await;
    assert_eq!(
        (code, v["error"].as_str()),
        (409, Some("voting_off")),
        "{v}"
    );

    let (code, _) = call(
        &r,
        "PUT",
        "/admin/api/roadmap/voting",
        Some(&ada),
        Some(r#"{"on":true}"#),
    )
    .await;
    assert_eq!(code, 403, "members cannot flip the switch");
    let (code, v) = call(
        &r,
        "PUT",
        "/admin/api/roadmap/voting",
        Some(&owner),
        Some(r#"{"on":true}"#),
    )
    .await;
    assert_eq!((code, v["on"].as_bool()), (200, Some(true)), "{v}");

    let (code, v) = call(&r, "POST", &vote_url(&open), Some(&ada), None).await;
    assert_eq!(
        (code, v["cast"].as_bool(), v["votes"].as_i64()),
        (200, Some(true), Some(1)),
        "{v}"
    );
    let (code, v) = call(&r, "POST", &vote_url(&open), Some(&ada), None).await;
    assert_eq!(
        (code, v["cast"].as_bool(), v["votes"].as_i64()),
        (200, Some(false), Some(1))
    );
    let (code, v) = call(&r, "POST", &vote_url(&shut), Some(&ada), None).await;
    assert_eq!(
        (code, v["error"].as_str()),
        (404, Some("no_item")),
        "private items take no votes"
    );

    let (code, v) = call(&r, "GET", "/admin/api/roadmap/items", Some(&ada), None).await;
    assert_eq!((code, v["manage"].as_bool()), (200, Some(false)));
    let items = v["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "members see public items only: {v}");
    assert_eq!(
        (items[0]["mine"].as_bool(), items[0]["votes"].as_i64()),
        (Some(true), Some(1))
    );

    let (_, v) = call(&r, "GET", "/admin/api/roadmap/items", Some(&owner), None).await;
    assert_eq!(
        v["items"].as_array().unwrap().len(),
        2,
        "managers see private items"
    );
    assert_eq!(v["voting"].as_bool(), Some(true));

    let st = &r.booted.state.store;
    st.write(|c| {
        c.execute(
            "UPDATE users SET deleted_at = '2026-01-01T00:00:00Z' WHERE id = ?1",
            [ada.user],
        )
    })
    .unwrap();
    let (_, v) = call(&r, "GET", "/admin/api/roadmap/items", Some(&owner), None).await;
    let row = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == open.as_str())
        .unwrap()
        .clone();
    assert_eq!(
        row["votes"].as_i64(),
        Some(0),
        "deleted account's vote not counted"
    );
}
