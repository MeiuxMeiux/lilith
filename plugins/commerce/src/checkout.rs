//! Checkout: cart -> placed order in one all-or-nothing transaction. The cart's lines
//! become a draft that `place` checks (lilith-pay rules: restrictions, caps, blocklist;
//! sellable; stock) and reserves; then the coupon is redeemed, tax and shipping priced,
//! totals frozen and the cart closed. Any refusal (a rule blocker's stable codes, the
//! neutral coupon code, an unknown tax group, an unconfigured driver) rolls back
//! everything: nothing reserved, redeemed or closed.

use lilith_pay::{rules, Currency};
use lilith_store::Ulid;

use crate::atomic::atomic;
use crate::cart::Owner;
use crate::cart_view::{cart_lines, open_cart, sweep_carts};
use crate::checkout_rows::{freeze, Frozen};
use crate::coupon::redeemable;
use crate::error::{refuse, CommerceError, Result};
use crate::fulfil::Drivers;
use crate::model::Commerce;
use crate::order_email::{clean_email, contact_in};
use crate::orders::event;
use crate::place_tx::{place_in, Place};
use crate::read::order_in;
use crate::revs::unknown;
use crate::stock::sweep;
use crate::tax::rate_in;
use crate::totals::{compute, Priced, Totals};

/// What a checkout needs besides the cart. The tax region is `buyer.region`.
#[derive(Debug, Clone, Copy)]
pub struct Checkout<'a> {
    pub coupon: Option<&'a str>,
    pub driver: &'a str,
    pub rules: &'a rules::Rules,
    pub buyer: &'a rules::Buyer,
    pub history: &'a rules::History,
}

/// A placed order and its frozen totals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub order: Ulid,
    pub totals: Totals,
}

impl Commerce {
    /// [`Commerce::checkout_with`] without a posted email (members get their profile's).
    pub fn checkout(&self, cart: Ulid, o: &Owner, c: &Checkout<'_>, d: &Drivers) -> Result<Placed> {
        self.checkout_with(cart, o, c, None, d)
    }

    /// Checkout that freezes a contact email onto the order: `email` when given (it
    /// must pass the email check), else a member's profile email. Requiring one for
    /// guests is the route's call (`POST /checkout`).
    pub fn checkout_with(
        &self,
        cart: Ulid,
        owner: &Owner,
        c: &Checkout<'_>,
        email: Option<&str>,
        d: &Drivers,
    ) -> Result<Placed> {
        let key = owner.key()?;
        let email = match email.map(clean_email) {
            Some(None) => return Err(CommerceError::Invalid("contact email".into())),
            Some(Some(e)) => Some(e),
            None => None,
        };
        let contact = self.contact_for(email.as_deref(), owner)?;
        let driver = d.get(c.driver)?;
        let region = c.buyer.region.as_str();
        let now = self.now()?;
        let exp = self.expiry(now)?;
        atomic(&self.store, |t| {
            sweep(t, now)?;
            sweep_carts(t, now)?;
            let currency = refuse!(open_cart(t, cart, &key)?);
            refuse!(Currency::parse(&currency));
            let lines = cart_lines(t, cart)?;
            if lines.is_empty() {
                return Ok(Err(CommerceError::Invalid("cart is empty".into())));
            }
            let order = Ulid::new();
            t.execute(
                "INSERT INTO commerce_orders (id, buyer, currency, state, created_ms)
                 VALUES (?1, ?2, ?3, 'draft', ?4)",
                (order, &key, &currency, now),
            )?;
            event(t, order, "state", None, "draft", now)?;
            for (variant, n) in &lines {
                t.execute(
                    "INSERT INTO commerce_draft_lines (order_id, variant_id, qty, set_ms)
                     VALUES (?1, ?2, ?3, ?4)",
                    (order, variant, n, now),
                )?;
            }
            let (r, buyer, h) = (c.rules, c.buyer, c.history);
            refuse!(place_in(t, order, &Place { r, buyer, h }, now, exp)?);
            let placed = refuse!(order_in(t, order)?.ok_or_else(|| unknown("order", order)));
            let mut priced = Vec::with_capacity(placed.lines.len());
            for l in &placed.lines {
                let rate = rate_in(t, &l.tax_group, region)?;
                let id = || unknown("tax group", format!("{}@{region}", l.tax_group));
                let rate_bps = refuse!(rate.ok_or_else(id));
                priced.push(Priced {
                    unit: l.unit,
                    qty: l.qty,
                    rate_bps,
                });
            }
            let subtotal = refuse!(placed.total()).cents();
            let coupon = match c.coupon {
                Some(code) => Some(refuse!(redeemable(t, code, &key, subtotal, now)?)),
                None => None,
            };
            let ship = refuse!(driver.quote(&placed));
            let totals = refuse!(compute(&priced, coupon.map(|x| x.1), ship));
            let f = Frozen {
                order,
                cart,
                owner: &key,
                region,
                coupon: coupon.map(|x| x.0),
                driver: driver.slug(),
                totals,
            };
            freeze(t, &f, now)?;
            contact_in(t, order, contact.as_ref(), now)?;
            Ok(Ok(Placed { order, totals }))
        })
    }
}
