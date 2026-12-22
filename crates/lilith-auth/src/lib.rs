//! lilith-auth: Passkeys, devices, sessions and RBAC.
//! Modules arrive with their cards (docs/CARDS.md): [`rbac`] is A2-01, [`webauthn`] is A2-02,
//! [`session`] is A2-04, [`devices`] is A2-03, [`setup`] is A2-05,
//! [`agent`] is A2-08, [`members`] is A2-09, [`hecate`] (ways in, passphrase) is LILITH-W3-02.

pub mod agent;
pub mod app_handoff; // LILITH-R3-17: system-browser passkey sign-in for the app
pub mod devices;
pub mod hecate;
pub mod magic; // DD-16: member magic-link sign-in + run-scoped staff grants
pub mod members;
pub mod rbac;
pub mod session;
pub mod setup;
pub mod webauthn;
