//! REL-16: the upload multipart reader (src/multipart.rs, compiled in at the it.rs root so no
//! module goes public). Any bytes, boundary and part cap: no panic, and an answer is
//! consistent (spans in order inside the body, at most the cap, each followed by the next
//! delimiter). A well-formed body reads back exactly; one cut, over-cap or with an over-long
//! header is refused. The reader never writes, so a temp root is not needed.
mod prop_gen;
use crate::multipart::{boundary, parse, parse_list, spans, Part};
use prop_gen::parts::{bnd, body, soup};
use prop_gen::run;

/// What every answer must satisfy, whatever the input.
fn consistent(body: &[u8], b: &str, cap: usize) -> Result<(), String> {
    let Some(sp) = spans(body, b, cap) else {
        return parse_list(body, b, cap)
            .is_none()
            .then_some(())
            .ok_or("list Some, spans None".into());
    };
    let next = format!("\r\n--{b}").into_bytes();
    let mut last = 0;
    for s in &sp {
        let ok = s.data.start >= last
            && s.data.start <= s.data.end
            && body.get(s.data.end..).is_some_and(|t| t.starts_with(&next));
        if !ok {
            return Err(format!("bad span {:?} (len {})", s.data, body.len()));
        }
        last = s.data.end;
    }
    let list = parse_list(body, b, cap).ok_or("spans Some, list None")?;
    let same = list.len() == sp.len()
        && list
            .iter()
            .zip(&sp)
            .all(|((n, p), s)| *n == s.name && p.data == body[s.data.clone()]);
    if sp.len() > cap || !same {
        return Err(format!(
            "{} spans, cap {cap}, list agrees: {same}",
            sp.len()
        ));
    }
    Ok(())
}

#[test]
fn any_bytes_never_panic_and_answers_are_consistent() {
    run("multipart soup", |r| {
        let b = bnd(r);
        let k = r.below(4);
        let mut x = if r.one_in(2) {
            body(r, &b, k).0
        } else {
            Vec::new()
        };
        x.extend(soup(r, &b));
        let cap = r.below(10);
        let _ = boundary(&String::from_utf8_lossy(&x));
        let _ = parse(&x, &b);
        consistent(&x, &b, cap)
    });
}

#[test]
fn well_formed_reads_back_and_near_misses_are_refused() {
    run("multipart near-valid", |r| {
        let b = bnd(r);
        let ct = format!("multipart/form-data; boundary=\"{b}\"");
        if boundary(&ct).as_deref() != Some(b.as_str()) {
            return Err(format!("boundary lost: {ct}"));
        }
        let k = r.below(9);
        let (x, want) = body(r, &b, k);
        let want: Vec<_> = want
            .into_iter()
            .map(|(n, data, filename)| (n, Part { data, filename }))
            .collect();
        if parse_list(&x, &b, 8).as_ref() != Some(&want) {
            return Err(format!("{k} parts did not read back"));
        }
        if k > 0 && parse_list(&x, &b, k - 1).is_some() {
            return Err(format!("{k} parts passed a cap of {}", k - 1));
        }
        let cut = r.below(x.len() - 3);
        if spans(&x[..cut], &b, 8).is_some() {
            return Err(format!("cut at {cut} of {} accepted", x.len()));
        }
        let mut y = x.clone();
        let at = r.below(y.len());
        y[at] = r.next() as u8;
        consistent(&y, &b, 8)
    });
}

#[test]
fn duplicate_names_and_long_headers_are_refused() {
    let b = "zz";
    let one = format!("--{b}\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n1\r\n");
    let dup = format!("{one}{one}--{b}--");
    assert!(parse(dup.as_bytes(), b).is_none());
    assert_eq!(parse_list(dup.as_bytes(), b, 8).map(|l| l.len()), Some(2));
    let pad = "x".repeat(1025);
    let long = format!(
        "--{b}\r\nContent-Disposition: form-data; name=\"a\"\r\nX: {pad}\r\n\r\n1\r\n--{b}--"
    );
    assert!(spans(long.as_bytes(), b, 8).is_none());
    assert!(boundary("multipart/form-data; boundary=").is_none());
    assert!(boundary(&format!("multipart/form-data; boundary={}", "a".repeat(71))).is_none());
}
