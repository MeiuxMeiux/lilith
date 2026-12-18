//! The signed copy: the version's text, the drawn signature and an evidence footer
//! (version sha256, signer, dependent, times, salted ip/ua hashes), as one PDF.

use crate::model::Version;
use crate::{path, pdf};

/// Everything printed on a signed copy.
#[derive(Debug)]
pub struct Copy<'a> {
    pub id: &'a str,
    pub version: &'a Version,
    pub signer: &'a str,
    pub dependent: &'a str,
    pub typed_name: &'a str,
    /// Already checked by [`path::parse`]; empty = typed name only.
    pub sig_path: &'a str,
    /// Initials on the key clauses, `(clause id, initials)`.
    pub initials: &'a [(String, String)],
    pub signed_ms: i64,
    pub expires_ms: i64,
    pub ip_hash: &'a str,
    pub ua_hash: &'a str,
}

fn when(ms: i64) -> String {
    format!("{ms} ms since 1970-01-01 UTC")
}

/// The PDF bytes for one signature.
pub fn render(c: &Copy<'_>) -> Vec<u8> {
    let v = c.version;
    let mut lines = vec![format!("{} (version {})", v.title, v.n), String::new()];
    lines.extend(pdf::wrap(&v.body_md));
    let mut pages = pdf::text_pages(&lines);
    let marks: Vec<String> = c.initials.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let marks = if marks.is_empty() {
        "none asked".to_string()
    } else {
        marks.join(", ")
    };
    let foot = [
        format!("Signed by: {} (typed name)", c.typed_name),
        format!("Signer account: {}", c.signer),
        format!("For dependent: {}", c.dependent),
        format!("Signed: {}", when(c.signed_ms)),
        format!("Expires: {}", when(c.expires_ms)),
        format!("Signature id: {}", c.id),
        format!("Document: {} version {}", v.slug, v.n),
        format!("Body sha256: {}", v.sha256),
        format!("IP hash (salted): {}", c.ip_hash),
        format!("User agent hash (salted): {}", c.ua_hash),
        format!("Initials on key clauses: {marks}"),
    ];
    let mut last = String::from("BT /F1 12 Tf 50 740 Td (Signature and evidence) Tj ET\n");
    match path::parse(c.sig_path) {
        Ok(s) if !s.is_empty() => last.push_str(&pdf::sig_stroke(&path::fit(&s), 50, 560)),
        _ => last
            .push_str("BT /F1 10 Tf 50 640 Td (Signed by typed name only; no drawn mark.) Tj ET\n"),
    }
    last.push_str("BT /F1 9 Tf 12 TL 50 520 Td\n");
    for l in foot {
        last.push_str(&format!("({}) Tj T*\n", pdf::esc(&l)));
    }
    last.push_str("ET\n");
    pages.push(last);
    pdf::document(&pages)
}
