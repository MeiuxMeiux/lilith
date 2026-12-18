//! Block -> HTML. Every string is escaped here; every URL passes `url.rs`.
use super::block::{island_name_ok, Block, Img, Link, Mark, RenderOpts, Span, MAX_DEPTH};
use super::url::{esc, safe_href, safe_src};

const FRAME: &str = "loading=\"lazy\" sandbox=\"allow-scripts allow-same-origin allow-presentation\" referrerpolicy=\"no-referrer\" allow=\"fullscreen\"";

fn img(i: &Img) -> String {
    let alt = esc(&i.alt);
    let tag = |s: String| format!("<img src=\"{}\" alt=\"{alt}\" loading=\"lazy\">", esc(&s));
    safe_src(&i.src).map(tag).unwrap_or_default()
}

fn cta(l: &Link) -> String {
    match safe_href(&l.href) {
        Some(h) => format!(
            "<a class=\"li-cta\" href=\"{}\">{}</a>",
            esc(&h),
            esc(&l.label)
        ),
        None => format!("<span class=\"li-cta\">{}</span>", esc(&l.label)),
    }
}

/// Marks nest in one fixed order (link outermost, code innermost); duplicates collapse.
fn span(s: &Span) -> String {
    let mut h = esc(&s.text);
    for (m, t) in [
        (Mark::Code, "code"),
        (Mark::Strike, "s"),
        (Mark::Underline, "u"),
        (Mark::Italic, "em"),
        (Mark::Bold, "strong"),
    ] {
        if s.marks.contains(&m) {
            h = format!("<{t}>{h}</{t}>");
        }
    }
    let link = s.marks.iter().find_map(|m| match m {
        Mark::Link { href } => Some(href),
        _ => None,
    });
    match link.and_then(|u| safe_href(u)) {
        Some(u) => format!("<a href=\"{}\" rel=\"nofollow ugc\">{h}</a>", esc(&u)),
        None => h,
    }
}

fn lang_ok(l: &str) -> bool {
    (1..=32).contains(&l.len())
        && l.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"+#._-".contains(&b))
}

fn id_ok(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn host_ok(h: &str, o: &RenderOpts) -> bool {
    !h.is_empty()
        && h.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
        && o.embed_hosts.iter().any(|a| a.eq_ignore_ascii_case(h))
}

impl Block {
    pub fn html_with(&self, o: &RenderOpts) -> String {
        self.html_at(o, 0)
    }

    fn html_at(&self, o: &RenderOpts, depth: usize) -> String {
        match self {
            Block::Heading { level, text } => {
                let l = (*level).clamp(1, 6);
                format!("<h{l}>{}</h{l}>", esc(text))
            }
            Block::Paragraph { text } => format!("<p>{}</p>", esc(text)),
            Block::Image { src, alt } => img(&Img {
                src: src.clone(),
                alt: alt.clone(),
            }),
            Block::List { ordered, items } => {
                let t = if *ordered { "ol" } else { "ul" };
                let li: String = items.iter().map(|i| format!("<li>{}</li>", esc(i))).collect();
                format!("<{t}>{li}</{t}>")
            }
            Block::Quote { text, cite } => {
                let c = cite
                    .as_deref()
                    .map(|c| format!("<footer>{}</footer>", esc(c)))
                    .unwrap_or_default();
                format!("<blockquote><p>{}</p>{c}</blockquote>", esc(text))
            }
            Block::Cta { label, href } => cta(&Link {
                label: label.clone(),
                href: href.clone(),
            }),
            Block::Island { name, text } if island_name_ok(name) => {
                format!("<div data-island=\"{name}\"><p>{}</p></div>", esc(text))
            }
            Block::Island { text, .. } => format!("<p>{}</p>", esc(text)),
            Block::RichText { spans } => format!("<p>{}</p>", spans.iter().map(span).collect::<String>()),
            Block::Code { lang, text } => {
                let l = lang.to_ascii_lowercase();
                let attr = if lang_ok(&l) { format!(" data-lang=\"{l}\"") } else { String::new() };
                format!("<pre class=\"li-code\"{attr}><code>{}</code></pre>", esc(text))
            }
            Block::Embed { host, id, title } if host_ok(host, o) && id_ok(id) => format!(
                "<iframe class=\"li-embed\" src=\"https://{host}/embed/{id}\" title=\"{}\" {FRAME}></iframe>",
                esc(title)
            ),
            Block::Embed { title, .. } => format!("<p class=\"li-embed\">{}</p>", esc(title)),
            Block::Facade(f) => f.html(),
            Block::Mixes(m) => m.html(),
            Block::Events(e) => e.html(),
            Block::Flavors(f) => f.html(),
            Block::Booking(b) => b.html(),
            Block::QuoteCard(q) => q.html(),
            Block::Contact(c) => c.html(),
            Block::Coin(c) => c.html(),
            Block::Posts(p) => p.html(),
            Block::Subscribe(s) => s.html(),
            Block::Marquee { items } => super::block::marquee_html(items),
            Block::Gallery { images } => {
                format!("<div class=\"li-gallery\">{}</div>", images.iter().map(img).collect::<String>())
            }
            Block::Columns { .. } if depth >= MAX_DEPTH => String::new(),
            Block::Columns { columns } => {
                let cols: String = columns
                    .iter()
                    .map(|c| {
                        let inner: String = c.iter().map(|b| b.html_at(o, depth + 1)).collect();
                        format!("<div class=\"li-col\">{inner}</div>")
                    })
                    .collect();
                format!("<div class=\"li-columns\">{cols}</div>")
            }
            Block::Hero { title, text, cta: link } => {
                let p = if text.is_empty() { String::new() } else { format!("<p>{}</p>", esc(text)) };
                let a = link.as_ref().map(cta).unwrap_or_default();
                format!("<section class=\"li-hero\" data-island=\"motion-scroll\"><h1>{}</h1>{p}{a}</section>", esc(title))
            }
            Block::TextFx { .. } => self.textfx_html(),
            Block::Links { title, items } => super::links::render_links(title.as_deref(), items).html,
        }
    }
}
