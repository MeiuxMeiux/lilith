//! One test binary for this crate (cargo links one ~100 MB binary per tests/*.rs root;
//! disk). Each tests/<name>.rs stays a module: run one with `cargo test --test it <name>::`.
//! Groups it_N.rs list the roots (150-line cap); shared kits live here, once.
#![allow(clippy::duplicate_mod, clippy::module_inception)]
mod common;
mod it_1;
mod web_rig;
