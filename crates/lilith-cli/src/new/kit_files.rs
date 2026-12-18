//! The artist kit's files (DS-55): content (pages, settings, mail). The UI test rig (DS-75) left
//! for new/rig.rs: every site gets it, kit or not. `.sh` files are written executable.

macro_rules! tmpl {
    ($k:literal, $p:literal) => {
        (
            $p,
            include_str!(concat!("../../../../templates/kits/", $k, "/", $p, ".tmpl")),
        )
    };
}

/// (output path, template text) for `lilith new --kit artist`.
pub const ARTIST: &[(&str, &str)] = &[
    tmpl!("artist", "site/pages/home.toml"),
    tmpl!("artist", "site/pages/about.toml"),
    tmpl!("artist", "site/pages/mixes.toml"),
    tmpl!("artist", "site/pages/gigs.toml"),
    tmpl!("artist", "site/pages/gallery.toml"),
    tmpl!("artist", "site/pages/press.toml"),
    tmpl!("artist", "site/pages/links.toml"),
    tmpl!("artist", "site/pages/book.toml"),
    tmpl!("artist", "site/pages/contact.toml"),
    tmpl!("artist", "site/pages/coming-soon.toml"),
    tmpl!("artist", "site/pages/coin.toml"),
    tmpl!("artist", "site/settings/nav.toml"),
    tmpl!("artist", "site/settings/socials.toml"),
    tmpl!("artist", "site/settings/content.toml"),
    tmpl!("artist", "site/settings/identity.toml"),
    tmpl!("artist", "site/settings/intake/requests.toml"),
    tmpl!("artist", "site/settings/coin/coin.toml"),
    tmpl!("artist", "mail/welcome.md"),
    tmpl!("artist", "mail/booking-received.md"),
    tmpl!("artist", "mail/booking-confirmed.md"),
    tmpl!("artist", "mail/booking-declined.md"),
    tmpl!("artist", "mail/contact-received.md"),
];
