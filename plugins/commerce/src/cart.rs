//! Carts: one open cart per member or guest. A guest token is stored only as a
//! SHA-256 hash. Lines are {variant, qty} history rows (newest wins, 0 removes);
//! every change returns the cart recomputed from live catalog prices. A cart expires
//! by status change `cart_ttl_ms` after it was opened (fixed, not sliding).

use lilith_pay::Currency;
use lilith_store::Ulid;

use crate::atomic::{atomic, hash};
use crate::cart_view::{cart_lines, open_cart, sweep_carts, view_in, CartView};
use crate::catalog::unknown;
use crate::error::{invalid, CommerceError, Result};
use crate::model::Commerce;
use crate::view::for_sale;

/// Most distinct lines one cart may hold.
pub const MAX_LINES: usize = 50;

/// Shortest guest token accepted (bytes); tokens are random, minted by the host.
pub const MIN_GUEST_TOKEN: usize = 16;

/// Who a cart belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    /// A signed-in member id.
    Member(String),
    /// A guest's raw cookie token; only its hash reaches the database.
    Guest(String),
}

impl Owner {
    /// The stored owner key: `member:<id>` or `guest:<sha256 hex>`.
    pub(crate) fn key(&self) -> Result<String> {
        match self {
            Owner::Member(id) if !id.is_empty() => Ok(format!("member:{id}")),
            Owner::Guest(tok) if tok.len() >= MIN_GUEST_TOKEN => Ok(format!("guest:{}", hash(tok))),
            _ => invalid("empty member id or short guest token"),
        }
    }
}

impl Commerce {
    /// The owner's open cart, or a new one in `currency`.
    pub fn cart_open(&self, owner: &Owner, currency: Currency) -> Result<Ulid> {
        let key = owner.key()?;
        let now = self.now()?;
        let exp = self.cart_expiry(now)?;
        Ok(self.store.write(|t| {
            sweep_carts(t, now)?;
            let open = t.opt::<(Ulid,)>(
                "SELECT id FROM commerce_carts WHERE owner = ?1 AND status = 'open'",
                [&key],
            )?;
            if let Some((id,)) = open {
                return Ok(id);
            }
            let id = Ulid::new();
            t.execute(
                "INSERT INTO commerce_carts (id, owner, currency, status, created_ms, expires_ms)
                 VALUES (?1, ?2, ?3, 'open', ?4, ?5)",
                (id, &key, currency.code(), now, exp),
            )?;
            Ok(id)
        })?)
    }

    /// The cart at live prices.
    pub fn cart(&self, cart: Ulid, owner: &Owner) -> Result<CartView> {
        self.put(cart, owner, None)
    }

    /// Add `n` (>= 1) units of `variant`.
    pub fn cart_add(&self, cart: Ulid, owner: &Owner, variant: Ulid, n: u32) -> Result<CartView> {
        crate::error::qty(n)?;
        self.put(cart, owner, Some((variant, Change::Add(i64::from(n)))))
    }

    /// Set `variant` to exactly `n` units (0 removes it).
    pub fn cart_set(&self, cart: Ulid, owner: &Owner, variant: Ulid, n: u32) -> Result<CartView> {
        self.put(cart, owner, Some((variant, Change::Set(i64::from(n)))))
    }

    pub fn cart_remove(&self, cart: Ulid, owner: &Owner, variant: Ulid) -> Result<CartView> {
        self.put(cart, owner, Some((variant, Change::Set(0))))
    }

    fn put(&self, cart: Ulid, owner: &Owner, change: Option<(Ulid, Change)>) -> Result<CartView> {
        let key = owner.key()?;
        let now = self.now()?;
        atomic(&self.store, |t| {
            sweep_carts(t, now)?;
            let currency = match open_cart(t, cart, &key)? {
                Ok(c) => c,
                Err(e) => return Ok(Err(e)),
            };
            if let Some((variant, change)) = change {
                if for_sale(t, variant)?.is_none() {
                    return Ok(Err(unknown("variant", variant)));
                }
                let lines = cart_lines(t, cart)?;
                let had = lines.iter().find(|l| l.0 == variant).map(|l| l.1);
                let n = match change {
                    Change::Add(n) => had.unwrap_or(0).saturating_add(n),
                    Change::Set(n) => n,
                };
                if had.is_none() && n > 0 && lines.len() >= MAX_LINES {
                    return Ok(Err(CommerceError::TooManyLines { max: MAX_LINES }));
                }
                t.execute(
                    "INSERT INTO commerce_cart_lines (cart_id, variant_id, qty, set_ms)
                     VALUES (?1, ?2, ?3, ?4)",
                    (cart, variant, n, now),
                )?;
            }
            view_in(t, cart, currency)
        })
    }
}

#[derive(Debug, Clone, Copy)]
enum Change {
    Add(i64),
    Set(i64),
}
