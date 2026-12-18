//! Catalog: sellable needs an active variant; edits are revisions; identity is unique.

mod common;

use common::{prod, rig, var};
use lilith_pay::Money;
use lilith_plugin_commerce::CommerceError;

#[test]
fn product_needs_an_active_variant_to_sell() {
    let r = rig();
    let p = r
        .shop
        .add_product("nocturne-mug", &prod("Nocturne Mug"))
        .unwrap();
    assert!(!r.shop.product(p).unwrap().sellable(), "no variant yet");
    let v = r.shop.add_variant(p, "NOC-MUG", &var("one", 1200)).unwrap();
    assert!(r.shop.product(p).unwrap().sellable());
    r.shop
        .edit_variant(
            v,
            &lilith_plugin_commerce::VariantRev {
                active: false,
                ..var("one", 1200)
            },
        )
        .unwrap();
    assert!(
        !r.shop.product(p).unwrap().sellable(),
        "only variant inactive"
    );
}

#[test]
fn edits_are_new_revisions_and_history_is_kept() {
    let r = rig();
    let p = r
        .shop
        .add_product("nocturne-cap", &prod("Nocturne Cap"))
        .unwrap();
    let v = r.shop.add_variant(p, "NOC-CAP", &var("one", 1800)).unwrap();
    assert_eq!(r.shop.edit_variant(v, &var("one", 2000)).unwrap(), 2);
    assert_eq!(r.shop.edit_product(p, &prod("Nocturne Cap II")).unwrap(), 2);
    let now = r.shop.product(p).unwrap();
    assert_eq!((now.rev, now.title.as_str()), (2, "Nocturne Cap II"));
    assert_eq!(now.variants[0].price, Money(2000));
    assert_eq!(
        now.variants[0].options.get("size").map(String::as_str),
        Some("one")
    );
    let revs = r.store.read(|t| {
        t.one::<(i64,)>(
            "SELECT COUNT(*) FROM commerce_variant_revs WHERE variant_id = ?1",
            [v],
        )
    });
    assert_eq!(revs.unwrap().0, 2, "old price row kept");
    let upd = r
        .store
        .write(|t| t.execute("UPDATE commerce_variant_revs SET price_cents = 1", []));
    assert!(upd.is_err(), "revisions are append-only");
}

#[test]
fn slug_and_sku_are_unique_and_validated() {
    let r = rig();
    let p = r.shop.add_product("nocturne-pin", &prod("Pin")).unwrap();
    assert!(matches!(
        r.shop.add_product("nocturne-pin", &prod("Pin")),
        Err(CommerceError::Duplicate(_))
    ));
    r.shop.add_variant(p, "NOC-PIN", &var("one", 300)).unwrap();
    assert!(matches!(
        r.shop.add_variant(p, "NOC-PIN", &var("two", 300)),
        Err(CommerceError::Duplicate(_))
    ));
    assert!(r.shop.add_product("bad slug", &prod("Pin")).is_err());
    assert!(
        r.shop.add_variant(p, "NOC-NEG", &var("one", -1)).is_err(),
        "negative price"
    );
    assert!(r
        .shop
        .edit_product(lilith_store::Ulid::new(), &prod("x"))
        .is_err());
}
