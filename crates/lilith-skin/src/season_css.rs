//! Season errors, stylesheet body and AA check against the active skin's two variants.
use crate::season::{Overrides, Season, SEASONS_MAX, SEASON_BANNER_MAX};
use crate::{parse_hex, ratio, PAIRS};
use std::collections::BTreeMap;

const LIGHT: &str = "[data-theme=\"light\"]";
/// AA for normal text, as `Level::Aa`.
const AA: f64 = 4.5;

/// Every way a season set or a season against a skin is refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SeasonError {
    #[error("at most {SEASONS_MAX} seasons, got {0}")]
    TooMany(usize),
    #[error("season id '{0}' must be a slug [a-z0-9-], 1..=32")]
    BadId(String),
    #[error("season id '{0}' is used twice")]
    DupId(String),
    #[error("season '{0}' needs a name of 1..=80 chars")]
    BadName(String),
    #[error("season '{0}' has an invalid start or end date")]
    BadDate(String),
    #[error("season '{0}' banner is over {SEASON_BANNER_MAX} chars")]
    BannerTooLong(String),
    #[error("season '{0}' must override the same tokens in dark and light")]
    VariantMismatch(String),
    #[error("season '{id}' overrides unknown token '{token}'")]
    UnknownToken { id: String, token: String },
    #[error("season '{id}' token '{token}' is not #rrggbb")]
    BadHex { id: String, token: String },
    #[error("seasons '{a}' and '{b}' overlap on {month}/{day}")]
    Overlap {
        a: String,
        b: String,
        month: u8,
        day: u8,
    },
    #[error("season '{id}' ({variant}): {fg} on {bg} is {ratio:.2}:1, needs 4.5:1")]
    Contrast {
        id: String,
        variant: &'static str,
        fg: String,
        bg: String,
        ratio: f64,
    },
}

pub type Tokens = BTreeMap<String, String>;

fn decls(body: &str, out: &mut Tokens) {
    for d in body.split([';', '\n']) {
        if let Some((k, v)) = d
            .trim()
            .strip_prefix("--li-")
            .and_then(|r| r.split_once(':'))
        {
            out.insert(k.trim().into(), v.trim().into());
        }
    }
}

/// A pack's tokens.css -> (dark, light) token maps; light is the default variant with the
/// `[data-theme="light"]` block laid over it (a pack without one shows its default).
pub fn skin_variants(css: &str) -> (Tokens, Tokens) {
    let (head, tail) = match css.find(LIGHT) {
        Some(i) => (&css[..i], &css[i + LIGHT.len()..]),
        None => (css, ""),
    };
    let mut dark = Tokens::new();
    decls(head, &mut dark);
    let mut light = dark.clone();
    if let Some(body) = tail.split_once('{').and_then(|(_, r)| r.split_once('}')) {
        decls(body.0, &mut light);
    }
    (dark, light)
}

fn check(
    s: &Season,
    variant: &'static str,
    skin: &Tokens,
    o: &Overrides,
) -> Result<(), SeasonError> {
    let get = |t: &str| o.get(t).or_else(|| skin.get(t)).and_then(|h| parse_hex(h));
    for (fg, bg) in PAIRS {
        if !o.contains_key(*fg) && !o.contains_key(*bg) {
            continue;
        }
        let r = match (get(fg), get(bg)) {
            (Some(f), Some(b)) => ratio(f, b),
            _ => 0.0,
        };
        if r < AA {
            let (fg, bg) = (fg.to_string(), bg.to_string());
            return Err(SeasonError::Contrast {
                id: s.id.clone(),
                variant,
                fg,
                bg,
                ratio: r,
            });
        }
    }
    Ok(())
}

/// Every checker pair touching an override must reach AA in both variants; the first
/// failure is a typed error naming the pair (nothing is nudged).
pub fn check_aa(s: &Season, dark: &Tokens, light: &Tokens) -> Result<(), SeasonError> {
    check(s, "dark", dark, &s.dark)?;
    check(s, "light", light, &s.light)
}

fn block(sel: &str, o: &Overrides) -> String {
    let body: String = o
        .iter()
        .map(|(k, v)| format!("--li-{k}:{};", v.to_ascii_lowercase()))
        .collect();
    format!("{sel}{{{body}}}\n")
}

/// The season sheet: dark on `[data-season]`, light on `[data-theme="light"]` and on
/// `auto` under `prefers-color-scheme: light`. Call after [`crate::season::validate`].
pub fn season_css(s: &Season) -> String {
    let sel = format!("[data-season=\"{}\"]", s.id);
    let mut out = String::new();
    if !s.dark.is_empty() {
        out.push_str(&block(&sel, &s.dark));
    }
    if !s.light.is_empty() {
        out.push_str(&block(&format!("{sel}{LIGHT}"), &s.light));
        let auto = block(&format!("{sel}[data-theme=\"auto\"]"), &s.light);
        out.push_str(&format!("@media (prefers-color-scheme: light){{{auto}}}\n"));
    }
    out
}
