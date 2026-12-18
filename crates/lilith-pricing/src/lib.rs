//! lilith-pricing (W5-01a): strict price book decode, quote, discount stack.
//!
//! Money is integer cents (`i64`), rates are basis points (`u32`, 10000 = 100%).
//!
//! Rounding rule (the only one): a basis-point share of a cent amount is
//! `cents * bps / 10000` rounded half to even, computed per line
//! (see [`round::bps_of`]).
//!
//! Stack order: combos first, then coupons in the policy's group order. When the
//! labour floor or the client cap bites, adjustments are trimmed in the reverse of
//! that order (last coupon group first, combos last).
pub mod book;
mod combo;
pub mod discount;
pub mod error;
pub mod lines;
pub mod offer;
mod offer_check;
pub mod quote;
pub mod receipt;
pub mod round;
mod stack;

pub use book::{Combo, Item, KnobOption, PriceBook, BOOK_VERSION};
pub use discount::{Coupon, CouponKind, Policy, LABOUR};
pub use error::{codes, PricingError};
pub use offer::Offer;
pub use quote::{quote, Adjustment, LineRequest, PricedLine, Quote, QuoteRequest};
pub use receipt::{receipt, Line, Receipt};
