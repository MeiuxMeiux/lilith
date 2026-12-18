//! The member portal islands' sheet (DD-03 household, DD-05 waivers, DD-07 runs booking, join,
//! sign-in: `li-hh-*` + `li-waiver-*`). Split out of `BASE_CSS` (BETA-CUT follow-up) so public
//! pages without a portal island do not load it; served as `/assets/portal.<hash>.css`.

/// The source sheet (tokens only, no raw colors).
pub const PORTAL_CSS: &str = include_str!("portal.css");

/// Islands styled by [`PORTAL_CSS`]; a page whose body mounts one links the sheet.
pub const PORTAL_ISLANDS: &[&str] = &[
    "household",
    "waiver",
    "runs-book",
    "runs-mine",
    "join",
    "sign-in",
    "portal-home",
];

/// [`PORTAL_CSS`] minified by build.rs; the bytes served at [`portal_href`].
pub fn portal_css() -> &'static str {
    include_str!(concat!(env!("OUT_DIR"), "/portal.min.css"))
}

/// `/assets/portal.<fnv64 of portal_css>.css`: the hash makes `immutable` safe.
pub fn portal_href() -> &'static str {
    include_str!(concat!(env!("OUT_DIR"), "/portal.href"))
}

/// True when `body` mounts a portal island (`data-island="<name>"`, quote-closed).
pub fn portal_page(body: &str) -> bool {
    PORTAL_ISLANDS
        .iter()
        .any(|n| body.contains(&format!("data-island=\"{n}\"")))
}

/// The `<link>` for a portal page, else "".
pub(super) fn link(body: &str) -> String {
    if portal_page(body) {
        format!("<link rel=\"stylesheet\" href=\"{}\">", portal_href())
    } else {
        String::new()
    }
}
