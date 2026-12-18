//! Cart read model, recomputed from live catalog prices on every call, and the cart
//! row helpers run inside a caller's transaction.

use lilith_pay::Money;
use lilith_store::{Conn, Ulid};

use crate::catalog::unknown;
use crate::error::{CommerceError, Tx};
use crate::view::for_sale;

/// One cart line at today's price.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CartLine {
    pub variant: Ulid,
    pub sku: String,
    pub title: String,
    pub unit: Money,
    pub qty: i64,
    /// unit * qty.
    pub line: Money,
    /// False when the product or variant has gone inactive (checkout refuses it).
    pub sellable: bool,
}

/// An open cart. `subtotal` sums every line at live prices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CartView {
    pub id: Ulid,
    pub currency: String,
    pub lines: Vec<CartLine>,
    pub subtotal: Money,
}

/// Newest non-zero qty per variant, in first-added order.
pub(crate) fn cart_lines(t: &Conn<'_>, cart: Ulid) -> lilith_store::Result<Vec<(Ulid, i64)>> {
    t.all(
        "SELECT d.variant_id, d.qty FROM commerce_cart_lines d
         WHERE d.cart_id = ?1 AND d.qty > 0 AND d.seq = (SELECT MAX(seq) FROM commerce_cart_lines
           WHERE cart_id = d.cart_id AND variant_id = d.variant_id)
         ORDER BY (SELECT MIN(seq) FROM commerce_cart_lines
           WHERE cart_id = d.cart_id AND variant_id = d.variant_id)",
        [cart],
    )
}

/// The cart's currency if it exists, belongs to `owner` and is open; else a neutral
/// unknown (someone else's cart looks the same as no cart).
pub(crate) fn open_cart(t: &Conn<'_>, cart: Ulid, owner: &str) -> Tx<String> {
    let row = t.opt::<(String, String, String)>(
        "SELECT owner, status, currency FROM commerce_carts WHERE id = ?1",
        [cart],
    )?;
    match row {
        Some((o, status, cur)) if o == owner => {
            if status == "open" {
                Ok(Ok(cur))
            } else {
                Ok(Err(CommerceError::Invalid(format!("cart is {status}"))))
            }
        }
        _ => Ok(Err(unknown("cart", cart))),
    }
}

/// Expire every open cart past its deadline (status change only; lines stay).
pub(crate) fn sweep_carts(t: &Conn<'_>, now: i64) -> lilith_store::Result<usize> {
    t.execute(
        "UPDATE commerce_carts SET status = 'expired', closed_ms = ?1
         WHERE status = 'open' AND expires_ms <= ?1",
        [now],
    )
}

pub(crate) fn view_in(t: &Conn<'_>, cart: Ulid, currency: String) -> Tx<CartView> {
    let mut lines = Vec::new();
    let mut subtotal = Money(0);
    for (variant, qty) in cart_lines(t, cart)? {
        let Some(s) = for_sale(t, variant)? else {
            return Ok(Err(unknown("variant", variant)));
        };
        let Some(line) = s.unit_cents.checked_mul(qty) else {
            return Ok(Err(CommerceError::Invalid("line total overflows".into())));
        };
        subtotal = match subtotal.checked_add(Money(line)) {
            Ok(m) => m,
            Err(e) => return Ok(Err(e.into())),
        };
        lines.push(CartLine {
            variant,
            sku: s.sku,
            title: s.title,
            unit: Money(s.unit_cents),
            qty,
            line: Money(line),
            sellable: s.sellable,
        });
    }
    Ok(Ok(CartView {
        id: cart,
        currency,
        lines,
        subtotal,
    }))
}
