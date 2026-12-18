mod common;
use common::*;
use lilith_skin::render::{jsonld, OgImage, Page, Renderer, Site, SitemapEntry, PAGE_TEMPLATE};

fn site() -> Site {
    Site::new("Nocturne", "https://nocturne.test", "/assets/islands.h.js").unwrap()
}
#[derive(Debug)]
struct Og;
impl OgImage for Og {
    fn og_image(&self, p: &Page) -> Option<String> {
        Some(format!("/og{}.png", p.path))
    }
}

#[test]
fn seo_meta_og_and_jsonld_round_trip() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let mut s = site();
    s.og = Box::new(Og);
    let r = Renderer::new(&e, s, 4);
    let pg = Page {
        path: "/about".into(),
        title: "About </script>".into(),
        description: "Why \"us\"".into(),
        ..Page::default()
    };
    let h = r.render(&pg).unwrap();
    assert!(h.contains("<link rel=\"canonical\" href=\"https://nocturne.test/about\">"));
    assert!(h.contains("property=\"og:image\" content=\"https://nocturne.test/og/about.png\""));
    assert!(h.contains("content=\"Why &quot;us&quot;\""));
    let start = h.find("application/ld+json\">").unwrap() + "application/ld+json\">".len();
    let raw = &h[start..start + h[start..].find("</script>").unwrap()];
    let v: serde_json::Value = serde_json::from_str(raw).unwrap();
    assert_eq!(v, jsonld(&r.site, &pg));
    assert_eq!(v["@type"], "WebPage");
    assert_eq!(v["name"], "About </script>");
    assert_eq!(v["url"], "https://nocturne.test/about");
}

#[test]
fn sitemap_round_trips() {
    let s = site();
    let entries = vec![
        SitemapEntry {
            path: "/".into(),
            lastmod: Some("2026-01-02".into()),
        },
        SitemapEntry {
            path: "/a?x=1&y=<2>".into(),
            lastmod: None,
        },
    ];
    let xml = lilith_skin::render::sitemap_xml(&s, &entries);
    assert!(xml.starts_with("<?xml") && xml.contains("urlset xmlns="));
    let un = |x: &str| {
        x.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#x27;", "'")
            .replace("&amp;", "&")
    };
    let got: Vec<SitemapEntry> = xml
        .split("<url>")
        .skip(1)
        .map(|u| {
            let get = |tag: &str| {
                u.split_once(&format!("<{tag}>"))
                    .map(|(_, r)| un(r.split_once(&format!("</{tag}>")).unwrap().0))
            };
            SitemapEntry {
                path: get("loc").unwrap().replace("https://nocturne.test", ""),
                lastmod: get("lastmod"),
            }
        })
        .collect();
    let want: Vec<_> = entries
        .iter()
        .map(|e| SitemapEntry {
            path: if e.path == "/" {
                "/".into()
            } else {
                e.path.clone()
            },
            ..e.clone()
        })
        .collect();
    assert_eq!(got, want);
    let j = serde_json::to_string(&entries).unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<SitemapEntry>>(&j).unwrap(),
        entries
    );
}

#[test]
fn bad_site_config_refused() {
    assert!(Site::new("n", "javascript:x", "/assets/islands.a.js").is_err());
    assert!(Site::new("n", "https://a.test", "https://cdn.test/islands.a.js").is_err());
}
