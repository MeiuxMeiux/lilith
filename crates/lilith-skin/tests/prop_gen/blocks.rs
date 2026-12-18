//! Random `Block` trees: every variant, `Columns` nesting past `MAX_DEPTH`, hostile
//! strings in every field, Links items around their caps.
use super::links::{link_items, links_title};
use super::strs::{chars, label, one_of, text, url};
use super::Rng;
use lilith_skin::render::{Block, Img, Link, Mark, Span, MAX_DEPTH, TEXTFX_MAX_TEXT};

pub const EMBED_HOST: &str = "video.nocturne.test";

#[rustfmt::skip]
const EFFECTS: &[&str] = &[
    "type", "Scramble", "type+dust", " wipe + glitch ", "type+type", "cascade+dissolve+dust",
    "type+dust+wipe+glitch", "", "+", "type+", "nope", "\"onload=x", "glitch+dust",
];
const ISLANDS: &[&str] = &[
    "report",
    "text-fx",
    "a1",
    "Bad",
    "x\" onload=\"y",
    "",
    "a b",
];
const LANGS: &[&str] = &["rust", "c++", "RUST", "c#", "x.y_z-1", "\"x", "", "a b"];
const HOSTS: &[&str] = &[
    EMBED_HOST,
    "VIDEO.nocturne.test",
    "evil.test",
    "video.nocturne.test/x",
];
const IDS: &[&str] = &["abc_-1", "A9", "a/b", "a?b", "", "x\"y"];

fn img(r: &mut Rng) -> Img {
    Img {
        src: url(r),
        alt: text(r),
    }
}

fn link(r: &mut Rng) -> Link {
    Link {
        label: text(r),
        href: url(r),
    }
}

fn span(r: &mut Rng) -> Span {
    let all = [
        Mark::Bold,
        Mark::Italic,
        Mark::Underline,
        Mark::Strike,
        Mark::Code,
    ];
    let mut marks: Vec<Mark> = (0..r.below(5)).map(|_| r.pick(&all).clone()).collect();
    if r.one_in(2) {
        marks.insert(r.below(marks.len() + 1), Mark::Link { href: url(r) });
    }
    Span {
        text: text(r),
        marks,
    }
}

fn textfx_text(r: &mut Rng) -> String {
    match r.below(5) {
        0 => chars(r, TEXTFX_MAX_TEXT),
        1 => chars(r, TEXTFX_MAX_TEXT + 1),
        _ => text(r),
    }
}

/// `k` nested `Columns` around one paragraph.
pub fn nest(k: usize, inner: Block) -> Block {
    (0..k).fold(inner, |b, _| Block::Columns {
        columns: vec![vec![b]],
    })
}

/// A random block; `depth` bounds `Columns` recursion (generation, not render).
pub fn block(r: &mut Rng, depth: usize) -> Block {
    let max = if depth > MAX_DEPTH + 2 { 15 } else { 16 };
    match r.below(max) {
        0 => Block::Heading {
            level: r.next() as u8,
            text: text(r),
        },
        1 => Block::Paragraph { text: text(r) },
        2 => Block::Image {
            src: url(r),
            alt: text(r),
        },
        3 => Block::List {
            ordered: r.one_in(2),
            items: (0..r.below(4)).map(|_| text(r)).collect(),
        },
        4 => Block::Quote {
            text: text(r),
            cite: r.one_in(2).then(|| text(r)),
        },
        5 => Block::Cta {
            label: text(r),
            href: url(r),
        },
        6 => Block::Island {
            name: one_of(r, ISLANDS),
            text: text(r),
        },
        7 => Block::RichText {
            spans: (0..r.below(4)).map(|_| span(r)).collect(),
        },
        8 => Block::Code {
            lang: one_of(r, LANGS),
            text: text(r),
        },
        9 => Block::Embed {
            host: one_of(r, HOSTS),
            id: one_of(r, IDS),
            title: text(r),
        },
        10 => Block::Gallery {
            images: (0..r.below(4)).map(|_| img(r)).collect(),
        },
        11 => Block::Hero {
            title: text(r),
            text: text(r),
            cta: r.one_in(2).then(|| link(r)),
        },
        12 => Block::TextFx {
            text: textfx_text(r),
            effect: one_of(r, EFFECTS),
            seed: r.one_in(2).then(|| r.next() as u32),
            level: r.next() as u8,
        },
        13 => Block::Links {
            title: links_title(r),
            items: link_items(r),
        },
        14 => Block::Paragraph { text: label(r) },
        _ => {
            let cols = (0..r.below(3) + 1)
                .map(|_| (0..r.below(3)).map(|_| block(r, depth + 1)).collect())
                .collect();
            Block::Columns { columns: cols }
        }
    }
}
