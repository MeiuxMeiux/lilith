//! Q13-02a: Links caps are typed errors (never truncation), over-cap renders empty with
//! every item counted dropped, refused hrefs drop exactly their items.
mod prop_gen;
use lilith_skin::render::{safe_href, Block, LinkItem, LinksError};
use lilith_skin::render::{LINKS_MAX_ITEMS, LINKS_MAX_LABEL, LINKS_MAX_NOTE};
use prop_gen::html::check;
use prop_gen::links::{link_items, links_title};
use prop_gen::run;

/// The caps, restated independently of links.rs.
fn expect(title: Option<&str>, items: &[LinkItem]) -> Option<LinksError> {
    let n = |s: &str| s.chars().count();
    if items.len() > LINKS_MAX_ITEMS {
        return Some(LinksError::TooManyItems { count: items.len() });
    }
    if let Some(c) = title.map(n).filter(|c| *c > LINKS_MAX_LABEL) {
        return Some(LinksError::TitleTooLong { chars: c });
    }
    items.iter().enumerate().find_map(|(i, it)| {
        let (l, k) = (n(&it.label), it.note.as_deref().map_or(0, n));
        if it.label.trim().is_empty() {
            Some(LinksError::EmptyLabel { item: i })
        } else if l > LINKS_MAX_LABEL {
            Some(LinksError::LabelTooLong { item: i, chars: l })
        } else if k > LINKS_MAX_NOTE {
            Some(LinksError::NoteTooLong { item: i, chars: k })
        } else {
            None
        }
    })
}

#[test]
fn links_caps_render_and_drop_counts() {
    run("links", |r| {
        let (title, items) = (links_title(r), link_items(r));
        let b = Block::Links {
            title: title.clone(),
            items: items.clone(),
        };
        let got = b.validate_links().err();
        let want = expect(title.as_deref(), &items);
        if got != want {
            return Err(format!("validate {got:?} != {want:?}"));
        }
        let out = b.links_render().ok_or("links_render None for Links")?;
        if out.html != b.html() {
            return Err("links_render html != Block::html".into());
        }
        if want.is_some() {
            return (out.html.is_empty() && out.dropped == items.len())
                .then_some(())
                .ok_or_else(|| format!("over-cap rendered {out:?}"));
        }
        check(&out.html, &[]).map_err(|e| format!("{e}\n{}", out.html))?;
        let kept = items
            .iter()
            .filter(|i| safe_href(&i.href).is_some())
            .count();
        let lis = out.html.matches("<li data-reveal>").count();
        if out.dropped != items.len() - kept || lis != kept {
            return Err(format!("dropped {} lis {lis} kept {kept}", out.dropped));
        }
        let absolute = out.html.matches("rel=\"noopener nofollow ugc\"").count();
        let plain = out.html.matches("rel=\"noopener\"").count();
        (absolute + plain == kept)
            .then_some(())
            .ok_or_else(|| format!("rel count {absolute}+{plain} != {kept}"))
    });
}

#[test]
fn non_links_blocks_have_no_links_render() {
    let p = Block::Paragraph {
        text: "Nocturne".into(),
    };
    assert!(p.links_render().is_none());
    assert!(p.validate_links().is_ok());
}
