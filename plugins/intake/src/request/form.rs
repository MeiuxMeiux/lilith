//! The no-JS side of `POST /request` (DS-14): a form-encoded body is decoded here, its
//! typed `date` + `start` + `end` (owner zone; an end at or before the start is the next
//! day) become `start_ms`/`end_ms`, and the answer is a `303` back to the page the form
//! sat on: `#book-sent`, or `?book_error=<http status>#book-step-1`.

use axum::http::request::Parts;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use jiff::civil::{Date, Time};

use super::rules::ReqRules;

/// `(start_ms, end_ms)` from `YYYY-MM-DD` and two `HH:MM` in the owner zone.
pub(crate) fn span_ms(r: &ReqRules, date: &str, start: &str, end: &str) -> Option<(i64, i64)> {
    let d: Date = date.trim().parse().ok()?;
    let t = |v: &str| v.trim().parse::<Time>().ok();
    let (a, b) = (d.to_datetime(t(start)?), d.to_datetime(t(end)?));
    let b = if b <= a {
        b.checked_add(jiff::Span::new().days(1)).ok()?
    } else {
        b
    };
    let ms = |x: jiff::civil::DateTime| {
        x.to_zoned(r.zone.clone())
            .ok()
            .map(|z| z.timestamp().as_millisecond())
    };
    Some((ms(a)?, ms(b)?))
}

/// The page to go back to: the form's own `back` path (the site fills it; the kernel
/// sends no Referer), else the own-origin `Referer` path, else `/`. Never another origin.
/// Shared by the contact route.
pub(crate) fn origin_path(head: &Parts, back: Option<&str>) -> String {
    let own = |p: &str| {
        p.starts_with('/')
            && !p.starts_with("//")
            && !p.contains(|c: char| c == '\\' || c.is_control())
    };
    if let Some(b) = back.filter(|b| own(b)) {
        return b[..b.find(['?', '#']).unwrap_or(b.len())].to_string();
    }
    let r = head
        .headers
        .get(header::REFERER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let host = head
        .headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("\0");
    let rest = r.split_once("://").map(|x| x.1).unwrap_or("");
    let path = rest.strip_prefix(host).filter(|p| own(p));
    let path = path.unwrap_or("/");
    path[..path.find(['?', '#']).unwrap_or(path.len())].to_string()
}

/// `303` back to the form's page: sent, or the refusal's status.
pub(crate) fn back(head: &Parts, to: Option<&str>, refused: Option<StatusCode>) -> Response {
    let p = origin_path(head, to);
    let to = match refused {
        None => format!("{p}#book-sent"),
        Some(c) => format!("{p}?book_error={}#book-step-1", c.as_u16()),
    };
    let mut res = StatusCode::SEE_OTHER.into_response();
    if let Ok(v) = HeaderValue::from_str(&to) {
        res.headers_mut().insert(header::LOCATION, v);
    }
    res
}

/// `a=b&c=d` (`+` is a space, `%XX` bytes, UTF-8 only); `None` on a bad escape.
pub(crate) fn decode(b: &[u8]) -> Option<Vec<(String, String)>> {
    let one = |p: &[u8]| -> Option<String> {
        let mut o = Vec::with_capacity(p.len());
        let mut i = 0;
        while i < p.len() {
            match p[i] {
                b'+' => o.push(b' '),
                b'%' => {
                    let h = std::str::from_utf8(p.get(i + 1..i + 3)?).ok()?;
                    o.push(u8::from_str_radix(h, 16).ok()?);
                    i += 2;
                }
                c => o.push(c),
            }
            i += 1;
        }
        String::from_utf8(o).ok()
    };
    let pairs = b.split(|c| *c == b'&').filter(|p| !p.is_empty());
    pairs
        .map(|p| {
            let (k, v) = p.split_at(p.iter().position(|c| *c == b'=').unwrap_or(p.len()));
            Some((one(k)?, one(v.get(1..).unwrap_or_default())?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_and_spans() {
        let d = decode(b"name=A+B&email=a%40b.co&x=").unwrap();
        assert_eq!(d[0], ("name".into(), "A B".into()));
        assert_eq!(d[1].1, "a@b.co");
        assert!(decode(b"a=%zz").is_none());
        let r = ReqRules::default();
        let (a, b) = span_ms(&r, "2027-01-02", "22:00", "02:00").unwrap();
        assert_eq!(b - a, 4 * 3_600_000, "end past midnight is next day");
        assert!(span_ms(&r, "2027-13-02", "22:00", "23:00").is_none());
    }

    #[test]
    fn back_prefers_own_path_field() {
        let (head, _) = axum::http::Request::new(()).into_parts();
        let at = |b: Option<&str>| {
            let r = back(&head, b, None);
            r.headers()[header::LOCATION].to_str().unwrap().to_string()
        };
        assert_eq!(at(Some("/book?x=1#y")), "/book#book-sent");
        for bad in [
            "//evil.test/",
            "/\\evil.test",
            "https://evil.test/",
            "/a\nb",
        ] {
            assert_eq!(at(Some(bad)), "/#book-sent", "{bad:?}");
        }
        assert_eq!(at(None), "/#book-sent");
    }
}
