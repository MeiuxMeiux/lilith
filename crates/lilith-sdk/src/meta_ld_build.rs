//! The five schema.org builders over [`Ld`]: Organization, WebSite, Person,
//! BreadcrumbList and the page node (type from [`Kind`]).

use super::super::{absolute, Kind, Metadata};
use super::{Ld, Val};

pub fn organization(name: &str, url: &str, logo: Option<&str>) -> Ld {
    Ld::new("Organization")
        .str("name", name)
        .str("url", url)
        .opt("logo", logo)
}

pub fn website(name: &str, url: &str) -> Ld {
    Ld::new("WebSite").str("name", name).str("url", url)
}

pub fn person(name: &str, url: Option<&str>) -> Ld {
    Ld::new("Person").str("name", name).opt("url", url)
}

/// `(name, path)` crumbs, root first; positions start at 1.
pub fn breadcrumbs(base: &str, crumbs: &[(&str, &str)]) -> Ld {
    let items = crumbs.iter().zip(1i64..).map(|((name, path), i)| {
        let li = Ld::new("ListItem")
            .val("position", Val::Num(i))
            .str("name", name);
        Val::Obj(li.str("item", &absolute(base, path)))
    });
    let list: Vec<Val> = items.collect();
    match list.is_empty() {
        true => Ld::new("BreadcrumbList"),
        false => Ld::new("BreadcrumbList").val("itemListElement", Val::List(list)),
    }
}

/// The page node for `m`: `@type` from its [`Kind`]; articles carry headline + dates.
pub fn page<M: Metadata + ?Sized>(m: &M, base: &str, author: Option<Ld>) -> Ld {
    let url = absolute(base, &m.canonical());
    let kind = m.kind();
    let name = if kind == Kind::Article {
        "headline"
    } else {
        "name"
    };
    let date = |t: Option<i64>| t.map(super::super::ld_date);
    let mut ld = Ld::new(kind.ld_type())
        .str(name, m.title())
        .str("description", m.description())
        .str("url", &url);
    ld = ld.opt("datePublished", date(m.published()).as_deref());
    ld = ld.opt("dateModified", date(m.updated()).as_deref());
    ld = ld.opt("image", m.og_image().map(|i| absolute(base, &i)).as_deref());
    match author {
        Some(a) => ld.val("author", Val::Obj(a)),
        None => ld,
    }
}
