//! The guide's Markdown subset as a block model (never raw HTML): `#`/`##`/`###` headings,
//! `![alt](shots/x.png)` pictures on their own line, `- ` list items, paragraphs.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Block {
    Heading { level: u8, text: String },
    Picture { alt: String, src: String },
    List { items: Vec<String> },
    Para { text: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub slug: String,
    pub title: String,
    pub blocks: Vec<Block>,
}

/// `![alt](src)` when the whole line is one picture.
pub fn picture(line: &str) -> Option<(String, String)> {
    let rest = line.trim().strip_prefix("![")?;
    let (alt, rest) = rest.split_once("](")?;
    let src = rest.strip_suffix(')')?;
    Some((alt.trim().to_string(), src.trim().to_string()))
}

/// Every picture reference anywhere in the text (inline ones included), with line numbers.
pub fn refs(text: &str) -> Vec<(usize, String, String)> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let mut s = line;
        while let Some(i) = s.find("![") {
            s = &s[i..];
            match picture_prefix(s) {
                Some((alt, src, used)) => {
                    out.push((n + 1, alt, src));
                    s = &s[used..];
                }
                None => s = &s[2..],
            }
        }
    }
    out
}

fn picture_prefix(s: &str) -> Option<(String, String, usize)> {
    let close = s.find("](")?;
    let end = s[close..].find(')')? + close;
    Some((
        s[2..close].trim().into(),
        s[close + 2..end].trim().into(),
        end + 1,
    ))
}

pub fn page(slug: &str, text: &str) -> Page {
    let mut blocks = Vec::new();
    let mut para: Vec<&str> = Vec::new();
    let mut list: Vec<String> = Vec::new();
    let flush = |blocks: &mut Vec<Block>, para: &mut Vec<&str>, list: &mut Vec<String>| {
        if !para.is_empty() {
            blocks.push(Block::Para {
                text: para.join(" "),
            });
            para.clear();
        }
        if !list.is_empty() {
            blocks.push(Block::List {
                items: std::mem::take(list),
            });
        }
    };
    for line in text.lines() {
        let t = line.trim();
        let level = t.chars().take_while(|c| *c == '#').count();
        if (1..=3).contains(&level) && t[level..].starts_with(' ') {
            flush(&mut blocks, &mut para, &mut list);
            blocks.push(Block::Heading {
                level: level as u8,
                text: t[level..].trim().into(),
            });
        } else if let Some((alt, src)) = picture(t) {
            flush(&mut blocks, &mut para, &mut list);
            blocks.push(Block::Picture { alt, src });
        } else if let Some(item) = t.strip_prefix("- ") {
            if !para.is_empty() {
                flush(&mut blocks, &mut para, &mut Vec::new());
            }
            list.push(item.trim().into());
        } else if t.is_empty() {
            flush(&mut blocks, &mut para, &mut list);
        } else {
            para.push(t);
        }
    }
    flush(&mut blocks, &mut para, &mut list);
    let title = blocks
        .iter()
        .find_map(|b| match b {
            Block::Heading { level: 1, text } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    Page {
        slug: slug.into(),
        title,
        blocks,
    }
}
