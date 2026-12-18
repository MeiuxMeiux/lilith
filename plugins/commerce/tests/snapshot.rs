//! Sale snapshot: placing copies the lines; later catalog edits never change them, and
//! a trigger refuses any UPDATE of a snapshot row.

mod common;

use common::{buyer, placed, rig, tee, usd, var};
use lilith_pay::{rules, Money};
use lilith_plugin_commerce::CommerceError;

#[test]
fn snapshot_survives_a_variant_price_change() {
    let r = rig();
    let (p, v) = tee(&r, 5);
    let o = placed(&r, v, 2);
    let before = r.shop.order(o).unwrap();
    assert_eq!(before.total().unwrap(), Money(5000));
    r.shop.edit_variant(v, &var("L", 9900)).unwrap();
    r.shop
        .edit_product(p, &common::prod("Renamed Tee"))
        .unwrap();
    let after = r.shop.order(o).unwrap();
    assert_eq!(after.lines(), before.lines());
    let l = &after.lines()[0];
    assert_eq!(
        (l.sku.as_str(), l.title.as_str(), l.unit, l.qty),
        ("NOC-TEE-M", "Nocturne Tee", Money(2500), 2)
    );
    assert_eq!(l.options.get("size").map(String::as_str), Some("M"));
    assert_eq!(l.tax_group, "standard");
}

#[test]
fn snapshot_rows_refuse_update_and_delete() {
    let r = rig();
    let (_, v) = tee(&r, 5);
    placed(&r, v, 1);
    let upd = r
        .store
        .write(|t| t.execute("UPDATE commerce_order_lines SET unit_cents = 1", []));
    assert!(upd.is_err());
    let del = r
        .store
        .write(|t| t.execute("DELETE FROM commerce_order_lines WHERE qty > 0", []));
    assert!(del.is_err());
}

#[test]
fn place_refuses_without_leaving_anything() {
    let r = rig();
    let (_, v) = tee(&r, 1);
    let o = r.shop.create_order("nocturne-ada", usd()).unwrap();
    r.shop.set_line(o, v, 2).unwrap();
    let none = (rules::Rules::default(), buyer(), rules::History::default());
    assert!(matches!(
        r.shop.place(o, &none.0, &none.1, &none.2),
        Err(CommerceError::Insufficient { .. })
    ));
    r.shop.set_line(o, v, 1).unwrap();
    let blocked = rules::Rules {
        restrictions: vec![rules::Restriction {
            category: "apparel".into(),
            regions_denied: vec!["US".into()],
            min_age: None,
        }],
        ..Default::default()
    };
    let err = r.shop.place(o, &blocked, &none.1, &none.2);
    assert!(matches!(err, Err(CommerceError::Blocked(_))), "{err:?}");
    let lines = r
        .store
        .read(|t| t.one::<(i64,)>("SELECT COUNT(*) FROM commerce_order_lines", []));
    assert_eq!(lines.unwrap().0, 0);
    assert_eq!(
        r.shop.level(v).unwrap().available,
        1,
        "no reservation left behind"
    );
    r.shop.place(o, &none.0, &none.1, &none.2).unwrap();
    assert_eq!(r.shop.level(v).unwrap().available, 0);
}
