//! One test binary for this crate (cargo links one ~100 MB binary per tests/*.rs root;
//! disk). Each tests/<name>.rs stays a module: run one with `cargo test --test it <name>::`.
//! Groups it_N.rs list the roots (150-line cap); shared kits live here, once.
//! Own [[test]] binaries (Cargo.toml): roots that set once-per-process state (proxy_trust:
//! trusted_proxies; anansi_fast, commerce_anansi: an unmoved anansi clock; site_art,
//! site_fonts, skin_*: product packs, faces, default skin) and one a peer claim held at
//! the merge (releases_unlock). Kit clocks: rig/clocks.rs.
// A kit a test file includes is compiled once per including module, as when each file was
// its own binary; only process-wide seams (rig, its clocks) are shared from here.
#![allow(clippy::duplicate_mod)]

mod it_1;
mod it_2;
mod it_3;
mod it_4;
mod it_5;
// REL-16: the upload multipart reader compiled in by path (no public module; its scan
// tests name crate::multipart, so it sits at this root). prop_multipart drives it.
#[path = "../src/multipart.rs"]
mod multipart;
mod rig;
#[cfg(feature = "sms")]
mod sms_kit;
#[cfg(feature = "tickets")]
mod tickets_kit;
