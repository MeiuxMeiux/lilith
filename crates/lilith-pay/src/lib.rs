//! lilith-pay: payment drivers, routing by product category, and the manual driver.
//! Purchase rules (region/age/caps/blocklist) and the signed age gate are pure too.
//! Integer cents only; a provider is configuration data, a driver is code.
//! Nothing here touches the network; a driver that does goes through lilith-egress.
pub mod driver;
pub mod error;
pub mod gate;
pub mod ledger;
pub mod manual;
pub mod money;
pub mod route;
pub mod rules;
pub mod status;
pub mod stripe; // DD-12: Checkout + webhook + refunds, test mode, off by default

pub use driver::{Caps, Driver, Op, PaymentId};
pub use error::{codes, PayError};
pub use gate::{AgeGate, GateError};
pub use ledger::{Ledger, MemLedger};
pub use manual::ManualDriver;
pub use money::{Currency, Money};
pub use route::{Matrix, Provider, Router};
pub use rules::{check, Blocker, Buyer, Cart, History, Line, Rules};
pub use status::{Payment, Status};
