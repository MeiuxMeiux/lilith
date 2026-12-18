//! Commerce (W5-03a, library part 1): catalog with variants, a stock ledger and the
//! order state machine. Integer cents only (`lilith_pay::Money`).
//!
//! - Catalog: products {slug, title, category, tax_group, active} and variants {sku,
//!   options, price, active}. Identity rows never change; edits are revision rows.
//!   A product is sellable when active with at least one active variant.
//! - Stock: append-only moves; on_hand/available are derived. Reserve runs inside
//!   `BEGIN IMMEDIATE` and refuses below zero; reservations expire by status change.
//! - Orders: `TRANSITIONS` is the whole machine; illegal steps are typed errors; every
//!   change appends an event row in the same transaction. `place` checks the
//!   `lilith_pay` purchase rules, reserves stock and freezes the sale snapshot
//!   (triggers forbid UPDATE). Payment status has one writer (see [`payment`] docs).
//! - W5-03b: carts (member or hashed guest token, live prices, MAX_LINES, expiry),
//!   coupons (hashed codes, redemption counted in the checkout tx, one neutral
//!   refusal), tax groups per region, totals (see [`totals`] for the one rounding
//!   rule) and fulfilment drivers (pickup, manual shipping). Checkout is atomic.
//! - Every `commerce_` table is additive and never deleted from; disabled = inert.

mod atomic;
mod cart;
mod cart_view;
mod catalog;
mod checkout;
mod checkout_rows;
mod coupon;
mod drivers;
mod error;
mod flow;
mod fulfil;
mod fulfil_flow;
mod ledger;
mod machine;
mod model;
mod options;
mod order_email;
mod order_tx;
mod orders;
pub mod payment;
mod place_tx;
mod read;
pub mod receipt;
mod revs;
mod stock;
mod tax;
pub mod totals;
mod view;
mod web;
mod web_admin;
mod web_admin_body;
mod web_catalog;
mod web_checkout;
mod web_gate;
mod web_host;
mod web_mine;
mod web_orders;
mod web_shop;
mod web_shop_gate;
mod web_staff;

use lilith_sdk::{MigrationSrc, Plugin};

pub use cart::{Owner, MAX_LINES, MIN_GUEST_TOKEN};
pub use cart_view::{CartLine, CartView};
pub use catalog::{ProductRev, VariantRev};
pub use checkout::{Checkout, Placed};
pub use coupon::CouponSpec;
pub use drivers::{Pickup, ShippingManual};
pub use error::{codes, CommerceError, Result};
pub use fulfil::{Drivers, Fulfilment, Record};
pub use machine::{next, Action, State, Transition, ACTIONS, STATES, TRANSITIONS};
pub use model::{system_clock, Clock, Commerce, Config};
pub use options::Options;
pub use order_email::MemberEmails;
pub use read::{Event, Order, SaleLine};
pub use receipt::{Due, Kind as ReceiptKind, Receipt};
pub use stock::Level;
pub use totals::{CouponKind, Priced, Totals};
pub use view::{Product, Variant};
pub use web::CommerceWeb;
pub use web_host::{shop_from, Bot, Caller, Host, Shop, CATALOG_PERM, FINANCE_PERM, FULFIL_PERM};

/// Migration plugin id (tables start with `commerce_`).
pub const PLUGIN: &str = "commerce";

/// The plugin without a host: migrations, settings and `/ping`. The host mounts
/// [`CommerceWeb`] for the full routes (W5-03c).
#[derive(Debug, Default, Clone, Copy)]
pub struct CommercePlugin;

impl Plugin for CommercePlugin {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![
            MigrationSrc {
                version: 1,
                sql: include_str!("../migrations/0001_init.sql"),
            },
            MigrationSrc {
                version: 2,
                sql: include_str!("../migrations/0002_cart.sql"),
            },
            MigrationSrc {
                version: 3,
                sql: include_str!("../migrations/0003_order_email.sql"),
            },
        ]
    }
    fn settings_schema(&self) -> Option<&'static str> {
        Some(include_str!("../settings.schema.json"))
    }
    fn routes(&self) -> Option<axum::Router> {
        Some(web::ping())
    }
}
