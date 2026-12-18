//! DD-43 per-page JSON-LD: a quote_card page carries a Service with an hourly Offer
//! (provider = the identity node), question headings make an FAQPage, and a page with
//! neither keeps its plain WebPage (no `@graph`).
use lilith_skin::render::{jsonld, quote::QuoteCard, Block, Chrome, Page, Site};
use serde_json::{json, Value};
use std::sync::Arc;

fn site() -> Site {
    Site::new("Bus", "https://bus.test", "/assets/islands.h.js").unwrap()
}

fn page(blocks: Vec<Block>, ld: Vec<Value>) -> Page {
    let chrome = Chrome {
        ld,
        ..Chrome::default()
    };
    Page {
        path: "/charter".into(),
        title: "Charter".into(),
        blocks,
        chrome: Arc::new(chrome),
        ..Page::default()
    }
}

fn card(rate: i64) -> Block {
    let q = json!({"title": "Charter the bus", "rate_cents": rate, "min_hours": 4, "max_hours": 18, "gratuity_bps": 2000, "note": "18 passengers max"});
    Block::QuoteCard(serde_json::from_value::<QuoteCard>(q).unwrap())
}

fn h(t: &str) -> Block {
    Block::Heading {
        level: 2,
        text: t.into(),
    }
}
fn p(t: &str) -> Block {
    Block::Paragraph { text: t.into() }
}

fn of_type<'a>(v: &'a Value, t: &str) -> Vec<&'a Value> {
    let g = v["@graph"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    g.iter().filter(|n| n["@type"] == t).collect()
}

#[test]
fn quote_card_is_a_service_with_an_hourly_offer() {
    let id = json!({"@type": "LocalBusiness", "@id": "https://bus.test/#identity", "name": "Bus"});
    let v = jsonld(&site(), &page(vec![card(15000)], vec![id]));
    let s = of_type(&v, "Service");
    assert_eq!(s.len(), 1, "{v}");
    let s = s[0];
    assert_eq!(s["name"], "Charter the bus");
    assert_eq!(s["provider"]["@id"], "https://bus.test/#identity");
    let o = &s["offers"];
    assert_eq!(
        (o["price"].as_str(), o["priceCurrency"].as_str()),
        (Some("150.00"), Some("USD"))
    );
    assert_eq!(o["priceSpecification"]["unitCode"], "HUR");
    assert_eq!(o["eligibleQuantity"]["minValue"], 4);
    assert_eq!(o["description"], "18 passengers max");
    assert_eq!(o["url"], "https://bus.test/charter");
}

#[test]
fn bad_card_and_no_identity_stay_safe() {
    let v = jsonld(&site(), &page(vec![card(-5)], vec![]));
    assert_eq!(v["@type"], "WebPage", "invalid card adds nothing: {v}");
    let v = jsonld(&site(), &page(vec![card(15050)], vec![]));
    let s = of_type(&v, "Service");
    assert_eq!(s[0]["offers"]["price"], "150.50");
    assert!(s[0].get("provider").is_none());
}

#[test]
fn question_headings_make_an_faq() {
    let b = vec![
        h("Who is it for?"),
        p("Kids."),
        Block::List {
            ordered: false,
            items: vec!["Birthdays".into(), "Prom".into()],
        },
        h("About us"),
        p("Not a question."),
        h("What does it cost?"),
        p("$150 an hour."),
        h("Empty question?"),
        h("Last?"),
        p("Yes."),
    ];
    let v = jsonld(&site(), &page(b, vec![]));
    let f = of_type(&v, "FAQPage");
    assert_eq!(f.len(), 1, "{v}");
    let qs = f[0]["mainEntity"].as_array().unwrap();
    let names: Vec<&str> = qs.iter().map(|q| q["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Who is it for?", "What does it cost?", "Last?"]);
    assert_eq!(qs[0]["acceptedAnswer"]["text"], "Kids.\n\nBirthdays, Prom");
    assert_eq!(qs[1]["acceptedAnswer"]["@type"], "Answer");
}

#[test]
fn one_question_or_plain_page_is_not_an_faq() {
    let v = jsonld(&site(), &page(vec![h("Ready?"), p("Go.")], vec![]));
    assert_eq!(v["@type"], "WebPage", "{v}");
    let v = jsonld(&site(), &page(vec![h("Hello"), p("World.")], vec![]));
    assert!(v.get("@graph").is_none());
}
