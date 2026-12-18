//! Rules for the non-default layout variants, scoped by the `data-li-*` body attributes.
//! One rule per line, none starting with `--li-`, so token parsers never read them.
//! Full bleed uses a clipped spread shadow, not 100vw, so no horizontal scrollbar appears.
use super::layout::{Header, Hero, Layout, Rhythm};

const CENTERED: &str = "[data-li-header=\"centered\"] .li-site-header { flex-direction: column; justify-content: center; text-align: center; gap: 0.75rem; }\n\
[data-li-header=\"centered\"] .li-site-header ul { justify-content: center; }\n";
const STICKY: &str = "[data-li-header=\"sticky\"] .li-site-header { position: sticky; top: 0; z-index: 10; background: var(--li-bg); }\n";
const FULL_BLEED: &str = "[data-li-hero=\"full-bleed\"] .li-hero { background: var(--li-surface); box-shadow: 0 0 0 100vmax var(--li-surface); clip-path: inset(0 -100vmax); padding-block: clamp(3rem, 12vh, 8rem); }\n";
const SPLIT: &str = "[data-li-hero=\"split\"] .li-hero { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 20rem), 1fr)); align-items: center; gap: 2rem; }\n";
const TIGHT: &str = "[data-li-rhythm=\"tight\"] main > * + * { margin-block-start: 1rem; }\n";
const AIRY: &str =
    "[data-li-rhythm=\"airy\"] main > * + * { margin-block-start: clamp(3rem, 8vh, 6rem); }\n";

pub fn css(l: &Layout) -> String {
    let header = match l.header {
        Header::Bar => "",
        Header::Centered => CENTERED,
        Header::Sticky => STICKY,
    };
    let hero = match l.hero {
        Hero::Standard => "",
        Hero::FullBleed => FULL_BLEED,
        Hero::Split => SPLIT,
    };
    let rhythm = match l.rhythm {
        Rhythm::Even => "",
        Rhythm::Tight => TIGHT,
        Rhythm::Airy => AIRY,
    };
    [header, hero, rhythm].concat()
}
