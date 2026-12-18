//! DD-43 per-page JSON-LD from the page's own blocks (no settings needed):
//! - a valid `quote_card` = a `Service` (provider = the identity node, when there is one)
//!   with an `Offer` priced per hour (USD, `UnitPriceSpecification` unitCode `HUR`) and
//!   the minimum hours as `eligibleQuantity`;
//! - two or more top-level headings ending in `?`, each followed by answer text = a
//!   `FAQPage` whose questions carry the text up to the next heading.
//!
//! Text is the page's own (escaped later by the `<script>` serialiser like every node).

use serde_json::{json, Value};

use crate::render::{quote::QuoteCard, Block, Page};

/// Fewest question/answer pairs that make a page an FAQ.
const MIN_FAQ: usize = 2;

/// The extra nodes for `page`, whose canonical URL is `url`.
pub(crate) fn nodes(page: &Page, url: &str) -> Vec<Value> {
    let identity = page.chrome.ld.iter().find_map(|n| {
        let id = n.get("@id")?.as_str()?;
        id.ends_with("/#identity").then(|| id.to_string())
    });
    let mut out: Vec<Value> = page
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::QuoteCard(q) if q.ok() => Some(service(q, &page.title, url, &identity)),
            _ => None,
        })
        .collect();
    out.extend(faq(&page.blocks, url));
    out
}

fn service(q: &QuoteCard, page_title: &str, url: &str, identity: &Option<String>) -> Value {
    let name = q.title.clone().unwrap_or_else(|| page_title.to_string());
    let price = format!("{}.{:02}", q.rate_cents / 100, q.rate_cents % 100);
    let mut offer = json!({
        "@type": "Offer",
        "url": url,
        "priceCurrency": "USD",
        "price": price,
        "priceSpecification": {
            "@type": "UnitPriceSpecification",
            "price": price,
            "priceCurrency": "USD",
            "unitCode": "HUR",
            "unitText": "hour",
        },
        "eligibleQuantity": {
            "@type": "QuantitativeValue",
            "minValue": q.min_hours,
            "maxValue": q.max_hours,
            "unitCode": "HUR",
        },
    });
    if let Some(note) = q.note.as_deref().filter(|n| !n.trim().is_empty()) {
        offer["description"] = note.trim().into();
    }
    let mut node = json!({"@type": "Service", "name": name, "url": url, "offers": offer});
    if let Some(id) = identity {
        node["provider"] = json!({"@id": id});
    }
    node
}

/// Plain text of an answer block, if it is one.
fn answer_text(b: &Block) -> Option<String> {
    let t = match b {
        Block::Paragraph { text } => text.clone(),
        Block::RichText { spans } => spans.iter().map(|s| s.text.as_str()).collect(),
        Block::List { items, .. } => items.join(", "),
        Block::Quote { text, .. } => text.clone(),
        _ => return None,
    };
    let t = t.trim().to_string();
    (!t.is_empty()).then_some(t)
}

fn faq(blocks: &[Block], url: &str) -> Option<Value> {
    let mut qs: Vec<(String, Vec<String>)> = Vec::new();
    let mut open = false; // inside a question's answer
    for b in blocks {
        match b {
            Block::Heading { text, .. } => {
                let q = text.trim();
                open = q.ends_with('?');
                if open {
                    qs.push((q.to_string(), Vec::new()));
                }
            }
            b if open => match answer_text(b) {
                Some(t) => qs.last_mut().into_iter().for_each(|q| q.1.push(t.clone())),
                None => open = false,
            },
            _ => {}
        }
    }
    let main: Vec<Value> = qs
        .into_iter()
        .filter(|(_, a)| !a.is_empty())
        .map(|(q, a)| {
            json!({
                "@type": "Question",
                "name": q,
                "acceptedAnswer": {"@type": "Answer", "text": a.join("\n\n")},
            })
        })
        .collect();
    (main.len() >= MIN_FAQ).then(|| json!({"@type": "FAQPage", "url": url, "mainEntity": main}))
}
