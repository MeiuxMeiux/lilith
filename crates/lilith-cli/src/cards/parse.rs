//! docs/CARDS.md reader, the same shape scripts/check.sh validates: `## Wave N: ...`
//! sections holding `### <ID> <title>` cards, each followed by
//! `Wave N | Depends: ... | Paths: ...`, `Goal:` and `Accept:` lines.

/// One card as written. `deps` are raw entries ("K1-02", "all of waves 1-12", "none" dropped).
#[derive(Debug, Clone)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub wave: String,
    pub deps: Vec<String>,
    pub paths: Vec<String>,
}

/// Cards in file order. `wave` is the section heading without `## ` (status.sh label).
pub fn cards(text: &str) -> Vec<Card> {
    let mut out: Vec<Card> = Vec::new();
    let mut wave = String::new();
    let mut header_next = false;
    for line in text.lines() {
        if let Some(w) = line.strip_prefix("## Wave ") {
            wave = format!("Wave {w}");
        } else if let Some(rest) = line.strip_prefix("### ") {
            let (id, title) = rest.split_once(' ').unwrap_or((rest, ""));
            out.push(Card {
                id: id.into(),
                title: title.into(),
                wave: wave.clone(),
                deps: Vec::new(),
                paths: Vec::new(),
            });
            header_next = true;
            continue;
        } else if header_next {
            if let Some(c) = out.last_mut() {
                header(line, c);
            }
        }
        header_next = false;
    }
    out
}

fn header(line: &str, c: &mut Card) {
    for part in line.split(" | ") {
        if let Some(d) = part.strip_prefix("Depends: ") {
            c.deps = d
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != "none")
                .map(String::from)
                .collect();
        } else if let Some(p) = part.strip_prefix("Paths: ") {
            c.paths = p.split(", ").flat_map(path_entry).collect();
        }
    }
}

/// One `Paths:` entry: a trailing ` (note)` dropped, one `{a,b}` group expanded.
pub fn path_entry(raw: &str) -> Vec<String> {
    let p = raw.split(" (").next().unwrap_or(raw).trim();
    match (p.find('{'), p.find('}')) {
        (Some(a), Some(b)) if a < b => p[a + 1..b]
            .split(',')
            .map(|alt| format!("{}{}{}", &p[..a], alt.trim(), &p[b + 1..]))
            .collect(),
        _ if p.is_empty() => Vec::new(),
        _ => vec![p.to_string()],
    }
}

/// The wave number of a section label ("Wave 12: agent surface (7)" -> 12).
pub fn wave_no(label: &str) -> Option<u32> {
    let n = label.strip_prefix("Wave ")?;
    n.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// A well-formed card id: one capital letter, digits, `-`, digits.
pub fn is_id(s: &str) -> bool {
    let mut it = s.splitn(2, '-');
    let (Some(a), Some(b)) = (it.next(), it.next()) else {
        return false;
    };
    let mut ac = a.chars();
    ac.next().is_some_and(|c| c.is_ascii_uppercase())
        && !ac.as_str().is_empty()
        && ac.as_str().chars().all(|c| c.is_ascii_digit())
        && !b.is_empty()
        && b.chars().all(|c| c.is_ascii_digit())
}

/// Card ids a dependency entry names: an id itself, or every card of
/// "all of wave N" / "all of waves A-B". Anything else names nothing.
pub fn dep_ids(dep: &str, all: &[Card]) -> Vec<String> {
    if is_id(dep) {
        return vec![dep.to_string()];
    }
    let span = dep
        .strip_prefix("all of waves ")
        .or_else(|| dep.strip_prefix("all of wave "));
    let Some(span) = span else {
        return Vec::new();
    };
    let (lo, hi) = span.split_once('-').unwrap_or((span, span));
    let (Ok(lo), Ok(hi)) = (lo.trim().parse::<u32>(), hi.trim().parse::<u32>()) else {
        return Vec::new();
    };
    all.iter()
        .filter(|c| wave_no(&c.wave).is_some_and(|w| (lo..=hi).contains(&w)))
        .map(|c| c.id.clone())
        .collect()
}
