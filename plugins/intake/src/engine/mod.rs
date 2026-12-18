//! The booking engine (docs/plans/booking-2026-12-15): pure modules, no IO, no clock.
//! Every instant is UTC milliseconds; every booking also carries its venue's IANA zone.
//! The plugin's stores and routes call these; tests drive them directly (scenario matrix).

pub mod change;
pub mod group;
pub mod invite;
pub mod mode;
pub mod preset;
pub mod quote;
pub mod recur;
pub mod remind;
pub mod rules;
pub mod slots;
pub mod span;
pub mod zone;

/// Why the engine refused. Callers match on the variant, not the text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EngineError {
    #[error("unknown time zone {0}")]
    Zone(String),
    /// A local time the clocks skip (spring forward); never silently moved.
    #[error("{local} does not exist in {zone} (clocks skip that hour)")]
    Gap { local: String, zone: String },
    #[error("invalid: {0}")]
    Invalid(String),
}

/// Engine result alias.
pub type Result<T> = std::result::Result<T, EngineError>;
