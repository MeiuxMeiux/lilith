//! One test binary for this crate (cargo links one ~100 MB binary per tests/*.rs root;
//! disk). Each tests/<name>.rs stays a module: run one with `cargo test --test it <name>::`.
//! Group it_1.rs lists the roots (150-line cap).
#![allow(clippy::duplicate_mod, clippy::module_inception)]
mod it_1;
