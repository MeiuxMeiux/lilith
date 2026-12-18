//! Markup for one mix card (split from `mixes.rs` at its line cap).
use super::{cover_ok, genre_key, length_ok, Mix};
use crate::render::url::{esc, safe_href};

impl Mix {
    pub(super) fn html(&self) -> String {
        let t = esc(&self.title);
        let keys: Vec<String> = self.genres.iter().map(|g| genre_key(g)).collect();
        let cover = match self.cover.as_deref().filter(|c| cover_ok(c)) {
            Some(c) => format!(
                "<img src=\"{}\" alt=\"\" loading=\"lazy\" decoding=\"async\">",
                esc(c)
            ),
            None => {
                let mono: String = self
                    .title
                    .trim()
                    .chars()
                    .take(1)
                    .flat_map(char::to_uppercase)
                    .collect();
                format!(
                    "<span class=\"li-mix-mono\" aria-hidden=\"true\">{}</span>",
                    esc(&mono)
                )
            }
        };
        let len = self.length.as_deref().filter(|l| length_ok(l));
        let len = len.map_or_else(String::new, |l| {
            format!("<span class=\"li-mix-len\">{l}</span>")
        });
        let chips: String = self
            .genres
            .iter()
            .map(|g| format!("<li>{}</li>", esc(g.trim())))
            .collect();
        let chips = if chips.is_empty() {
            chips
        } else {
            format!("<ul class=\"li-chips\">{chips}</ul>")
        };
        let act = match (self.facade(), self.href.as_deref().and_then(safe_href)) {
            (Some(f), _) => format!(
                "<button type=\"button\" class=\"li-mix-play\" data-provider=\"{}\" data-media=\"{}\" \
                 aria-label=\"Play: {t}\"><span class=\"li-facade-art\" aria-hidden=\"true\"></span></button>",
                f.provider,
                esc(&f.media)
            ),
            (None, Some(h)) => format!("<a class=\"li-mix-link\" href=\"{}\" rel=\"noopener\">Listen</a>", esc(&h)),
            _ => String::new(),
        };
        format!(
            "<li class=\"li-mix\" data-reveal data-genres=\"{}\"><div class=\"li-mix-cover\">{cover}</div>\
             <div class=\"li-mix-body\"><h3 class=\"li-mix-title\">{t}</h3>{len}{chips}</div>{act}</li>",
            esc(&keys.join("|"))
        )
    }
}
