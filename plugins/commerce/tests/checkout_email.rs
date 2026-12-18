//! W5-04c contact email: a given email is cleaned and frozen onto the order; a member
//! without one gets their profile email at place time (later profile edits do not move
//! it). Guards live in checkout_email_guard.rs.

mod common;

use common::shop::{cart_with, drivers, member, shop};
use common::{buyer, Rig};
use lilith_pay::rules;
use lilith_plugin_commerce::{Checkout, Owner, Placed};
use lilith_store::Ulid;

const GUEST: &str = "nocturne-guest-token-0123456789abcdef";

fn go(
    r: &Rig,
    cart: Ulid,
    o: &Owner,
    email: Option<&str>,
) -> lilith_plugin_commerce::Result<Placed> {
    let (rules, h, b) = (rules::Rules::default(), rules::History::default(), buyer());
    let c = Checkout {
        coupon: None,
        driver: "pickup",
        rules: &rules,
        buyer: &b,
        history: &h,
    };
    r.shop.checkout_with(cart, o, &c, email, &drivers())
}

/// The auth table lilithd shares with the plugin, reduced to what checkout reads.
fn profiles(r: &Rig, email: &str) {
    r.store
        .write(|t| {
            t.execute(
                "CREATE TABLE member_profiles (user_id TEXT PRIMARY KEY, email TEXT)",
                (),
            )?;
            t.execute(
                "INSERT INTO member_profiles VALUES ('nocturne-ada', ?1)",
                [email],
            )?;
            Ok(())
        })
        .unwrap();
}

fn set_profile(r: &Rig, email: &str) {
    let q = "UPDATE member_profiles SET email = ?1 WHERE user_id = 'nocturne-ada'";
    r.store.write(|t| t.execute(q, [email])).unwrap();
}

#[test]
fn guest_email_is_trimmed_and_frozen() {
    let (r, v) = shop(5);
    let g = Owner::Guest(GUEST.into());
    let cart = cart_with(&r, &g, v, 1);
    let p = go(&r, cart, &g, Some("  buyer@nocturne.example ")).unwrap();
    assert_eq!(
        r.shop.order_email(p.order).unwrap().as_deref(),
        Some("buyer@nocturne.example")
    );
}

#[test]
fn member_defaults_to_profile_email_frozen_at_place_time() {
    let (r, v) = shop(5);
    profiles(&r, "ada@nocturne.example");
    let m = member();
    let p = go(&r, cart_with(&r, &m, v, 1), &m, None).unwrap();
    let given = go(
        &r,
        cart_with(&r, &m, v, 1),
        &m,
        Some("ada.work@nocturne.example"),
    )
    .unwrap();
    set_profile(&r, "ada.new@nocturne.example");
    assert_eq!(
        r.shop.order_email(p.order).unwrap().as_deref(),
        Some("ada@nocturne.example")
    );
    let want = Some("ada.work@nocturne.example");
    assert_eq!(
        r.shop.order_email(given.order).unwrap().as_deref(),
        want,
        "given wins"
    );
    let later = go(&r, cart_with(&r, &m, v, 1), &m, None).unwrap();
    let want = Some("ada.new@nocturne.example");
    assert_eq!(r.shop.order_email(later.order).unwrap().as_deref(), want);
}

#[test]
fn member_without_profile_table_or_email_has_none() {
    let (r, v) = shop(5);
    let m = member();
    let p = go(&r, cart_with(&r, &m, v, 1), &m, None).unwrap();
    assert_eq!(
        r.shop.order_email(p.order).unwrap(),
        None,
        "bare plugin store"
    );
    profiles(&r, "not an email");
    let p = go(&r, cart_with(&r, &m, v, 1), &m, None).unwrap();
    assert_eq!(
        r.shop.order_email(p.order).unwrap(),
        None,
        "unclean profile email skipped"
    );
}
