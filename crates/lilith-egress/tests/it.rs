//! One test binary for this crate (cargo links one ~100 MB binary per tests/*.rs root;
//! disk). Each tests/<name>.rs stays a module: run one with `cargo test --test it <name>::`.
//! Groups it_N.rs list the roots (150-line cap); shared kits live here, once.
//! inflight_cap and deadline_cap are their own [[test]]s: each fills the process-wide cap.
#![allow(clippy::duplicate_mod, clippy::module_inception)]
mod it_1;
