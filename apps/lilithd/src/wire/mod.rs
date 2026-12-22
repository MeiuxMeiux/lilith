//! Compiled plugins (W1-05..W5-11b) behind cargo features (default on; sms off); echo (`../echo.rs`) always. The kernel gate mounts routes at `/p/<id>`; a per-minute tick runs each [`RECURRING`] kind an enabled plugin handles (publish sweep notes/content.md, mail outbox notes/mail.md); [`perms`] registers on enable. [`compiled`]: every compiled-in plugin, in order; job runners read `wiring` once boot attaches it.
pub mod agents; // OH-38: owner mints/lists/revokes agent tokens
pub mod anansi;
pub mod anansi_held;
#[cfg(feature = "backups")]
pub mod backups;
#[cfg(feature = "calendar")]
pub mod calendar; // DS-15
#[cfg(feature = "changelog")]
pub mod changelog; // DS-76: off by default
#[cfg(feature = "channels")]
pub mod channels; // CHAN-MOUNT: off by default, Loopback only
mod compiled; // the plugin list (kept out of this file's line budget)
pub use compiled::compiled;
pub mod coin; // DS-88: feature `coin` (inner cfg), off by default
#[cfg(feature = "commerce")]
pub mod commerce;
#[cfg(feature = "community")]
pub mod community;
#[cfg(feature = "content")]
pub mod content;
#[cfg(feature = "credits")]
pub mod credits;
#[cfg(feature = "crew")]
pub mod crew; // DD-10: off by default
#[cfg(feature = "curtain")]
pub mod curtain; // DS-22
pub mod dantalion; // W7-02: feature `dantalion` (inner cfg)
#[cfg(feature = "desk")]
pub mod desk;
#[path = "../echo.rs"]
pub mod echo;
#[cfg(feature = "events")]
pub mod events; // DS-10
#[cfg(feature = "content")] // reads the site islands loader
pub mod feedback_pin; // DS-49: pin mount on let-by curtained pages
#[cfg(feature = "funnels")]
pub mod funnels; // F8-07: off by default
#[cfg(feature = "funnels")]
pub mod funnels_bot;
#[cfg(feature = "funnels")]
pub mod funnels_host;
#[cfg(feature = "genart")]
pub mod genart_mount; // G9-MOUNT handlers (feature `genart`)
pub mod genart_routes; // G9-MOUNT: /admin/api/genart (404 without genart)
#[cfg(feature = "genart")]
pub mod genart_spend; // G9-SPEND-ADAPTER: genart Spend over StoreLedger
pub mod hearth; // HEARTH-02: pre-owner wizard gate (off unless --hearth)
pub mod hearth_doctor; // HEARTH-06: wizard step 0 rows
#[cfg(feature = "household")]
pub mod household; // DD-02: off by default
#[cfg(feature = "intake")]
pub mod intake;
pub mod invite_redeem; // OH-39: /admin/invite redemption (public begin/finish)
mod jobs;
#[cfg(feature = "licensing")]
pub mod licensing;
pub mod listen; // W6-06b: always mounted; 404 unless Dantalion is compiled in and on
pub mod listen_files;
pub mod listen_media;
mod listen_page;
pub mod magic; // DD-16: member magic links + staff roles (mount is a follow-up)
#[cfg(feature = "mail")]
pub mod mail;
#[cfg(feature = "mail")]
mod mail_admin;
#[cfg(feature = "mail")]
pub mod mail_gate;
mod mail_host;
#[cfg(feature = "mail")]
pub mod mail_probe;
#[cfg(feature = "media")]
pub mod media; // off by default
pub mod members;
pub mod onboarding; // DS-64 first-run checklist
#[cfg(all(feature = "runs", feature = "intake"))]
pub mod one_bus;
pub mod pages; // W7-04a
pub mod pay_stripe; // DD-12: Stripe egress wire + vault signer (driver off until keyed)
pub mod pay_stripe_routes; // DD-12W: admin status + signed webhook
pub mod perms;
#[cfg(feature = "pricing")]
pub mod pricing;
pub mod readiness; // DD-14
#[cfg(feature = "roadmap")]
pub mod roadmap;
pub mod roadmap_votes; // DS-61: 404 roadmap_off without roadmap
#[cfg(feature = "runs")]
pub mod runs; // DD-06: off by default
pub mod runs_day; // DD-08W: day-of routes (feature `runs`, inner cfg)
pub mod search;
#[cfg(feature = "sms")]
pub mod sms;
#[cfg(feature = "telemetry")]
pub mod telemetry;
pub mod tickets_gate; // W7-05b: feature `tickets`, off by default
pub mod visits; // OH-02: feature `visits` (off by default; wrap is a no-op without it)
#[cfg(feature = "waivers")]
pub mod waivers; // DD-04: off by default
pub use jobs::{now_ms, queue, spawn_ticker, tick};
pub use mail_host::{egress, egress_registry, host, vault_probes, Attached, Wiring};
#[cfg(feature = "content")] // W4-05d: the one IndexNow queue content + desk feed (boot owns it)
pub type Index = std::sync::Arc<crate::site::publish::IndexQueue>;
#[cfg(not(feature = "content"))]
pub type Index = ();
pub const PUBLISH_JOB: &str = "content.publish";
pub const MAIL_SEND_JOB: &str = "mail.send";
pub const DANTALION_JOB: &str = "dantalion.step"; // W7-02: only with feature `dantalion`
pub const CHANNELS_JOB: &str = "channels.send"; // CHAN-MOUNT: outbox drain (feature `channels`)
pub const CAL_JOB: &str = "calendar.sync"; // DS-15: due every 10 min (plugin decides)
pub const INTAKE_JOB: &str = "intake.tick"; // BK-11: hold expiry + reminders (wire/intake_tick.rs)
pub const RECURRING: [&str; 6] = [
    PUBLISH_JOB,
    MAIL_SEND_JOB,
    DANTALION_JOB,
    CHANNELS_JOB,
    CAL_JOB,
    INTAKE_JOB,
];
