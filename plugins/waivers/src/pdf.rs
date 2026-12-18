//! A std-only PDF 1.4 writer: Helvetica text pages, one signature path, an evidence
//! footer. Text is ASCII (anything else becomes `?`), escaped for PDF strings.

/// Letter, in points.
const W: i32 = 612;
const H: i32 = 792;
const LEFT: i32 = 50;
const LINE: i32 = 13;
const TOP: i32 = H - 60;
const BOTTOM: i32 = 60;
const WRAP: usize = 95;

/// Escape for a PDF literal string; non-ASCII and control characters become `?`.
pub fn esc(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '(' | ')' | '\\' => format!("\\{c}"),
            ' '..='~' => c.to_string(),
            _ => "?".into(),
        })
        .collect()
}

/// Hard-wrap each source line at [`WRAP`] characters, on spaces where possible.
pub fn wrap(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let mut line = String::new();
        for word in raw.split(' ') {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > WRAP {
                out.push(std::mem::take(&mut line));
            }
            let mut w = word;
            while w.chars().count() > WRAP {
                let cut = w.char_indices().nth(WRAP).map_or(w.len(), |(i, _)| i);
                out.push(w[..cut].to_string());
                w = &w[cut..];
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(w);
        }
        out.push(line);
    }
    out
}

/// Content streams, one per page, for `lines` of 10 pt text.
pub fn text_pages(lines: &[String]) -> Vec<String> {
    let per = usize::try_from((TOP - BOTTOM) / LINE).unwrap_or(1).max(1);
    lines
        .chunks(per)
        .map(|chunk| {
            let mut s = format!("BT /F1 10 Tf {LINE} TL {LEFT} {TOP} Td\n");
            for l in chunk {
                s.push_str(&format!("({}) Tj T*\n", esc(l)));
            }
            s.push_str("ET\n");
            s
        })
        .collect()
}

/// Stroke an absolute `M x y L x y ...` path (400 x 150 box) into a box at (`x`, `y`).
pub fn sig_stroke(path: &str, x: i32, y: i32) -> String {
    let mut s = format!("0.5 w {x} {y} 400 150 re S\n1.2 w\n");
    let toks: Vec<&str> = path.split_whitespace().collect();
    let mut i = 0;
    while i + 2 < toks.len() {
        let op = if toks[i] == "M" { "m" } else { "l" };
        let (px, py) = (toks[i + 1], toks[i + 2]);
        let (Ok(px), Ok(py)) = (px.parse::<f32>(), py.parse::<f32>()) else {
            break;
        };
        s.push_str(&format!(
            "{:.1} {:.1} {op}\n",
            x as f32 + px,
            y as f32 + 150.0 - py
        ));
        i += 3;
    }
    s.push_str("S\n");
    s
}

/// The whole file: catalog, page tree, one font, then each page and its stream.
pub fn document(pages: &[String]) -> Vec<u8> {
    let n = pages.len();
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    let mut objs = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    for (i, body) in pages.iter().enumerate() {
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] \
             /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
            5 + 2 * i
        ));
        objs.push(format!(
            "<< /Length {} >>\nstream\n{body}endstream",
            body.len()
        ));
    }
    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = Vec::with_capacity(objs.len());
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1);
    for off in offsets {
        tail.push_str(&format!("{off:010} 00000 n \n"));
    }
    tail.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objs.len() + 1
    ));
    out.extend_from_slice(tail.as_bytes());
    out
}
