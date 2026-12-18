//! `lilith cards new <ID> <title>`: append a house-style card skeleton to the end of its wave
//! section in docs/CARDS.md and bump the section's `(n)` count. The wave comes from the id
//! digit. Refused (nothing written) when the id exists, the wave has no section, or the new
//! card would add a cycle or a same-wave path overlap. Write = create_new tmp + rename.

use super::{check, parse};
use crate::contract::{Exit, Fail};
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;

pub struct New {
    pub id: String,
    pub title: String,
    pub depends: String,
    pub paths: String,
}

pub fn run(file: &Path, n: &New) -> Result<Value, Fail> {
    let usage = |m: String| Fail::new(Exit::Usage, m);
    if !parse::is_id(&n.id) {
        return Err(usage(format!("bad card id {:?}", n.id)).instruct("ids look like K1-02"));
    }
    if n.title.trim().is_empty() {
        return Err(usage("a card needs a title".into()));
    }
    let wave: u32 = n.id[1..n.id.find('-').unwrap_or(1)].parse().unwrap_or(0);
    let text =
        std::fs::read_to_string(file).map_err(|e| usage(format!("{}: {e}", file.display())))?;
    if parse::cards(&text).iter().any(|c| c.id == n.id) {
        return Err(Fail::new(
            Exit::Conflict,
            format!("card {} already exists", n.id),
        ));
    }
    let card = format!(
        "### {} {}\nWave {wave} | Depends: {} | Paths: {}\nGoal: TODO\nAccept: TODO\n",
        n.id,
        n.title.trim(),
        n.depends,
        n.paths
    );
    let out = insert(&text, wave, &card).ok_or_else(|| {
        usage(format!(
            "no \"## Wave {wave}:\" section in {}",
            file.display()
        ))
        .instruct("add the wave heading first; cards sit under their wave")
    })?;
    let mine: Vec<_> = check::findings(&parse::cards(&out))
        .into_iter()
        .filter(|f| f.cards.contains(&n.id))
        .map(|f| f.detail)
        .collect();
    if !mine.is_empty() {
        return Err(Fail::new(Exit::Guard, mine.join("; "))
            .instruct("pick other paths or dependencies; nothing was written")
            .with_data(json!({"findings": mine})));
    }
    write(file, &out)?;
    Ok(json!({"file": file.display().to_string(), "id": n.id, "wave": wave}))
}

/// `text` with `card` at the end of wave `wave`'s section and its heading count bumped.
fn insert(text: &str, wave: u32, card: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let head = lines.iter().position(|l| {
        l.strip_prefix("## ").and_then(parse::wave_no) == Some(wave) && l.starts_with("## Wave ")
    })?;
    let end = (head + 1..lines.len())
        .find(|&i| lines[i].starts_with("## "))
        .unwrap_or(lines.len());
    let mut body_end = end;
    while body_end > head + 1 && lines[body_end - 1].trim().is_empty() {
        body_end -= 1;
    }
    let mut out: Vec<String> = Vec::new();
    out.push(bump(lines[head]));
    out.extend(lines[head + 1..body_end].iter().map(|s| s.to_string()));
    out.push(String::new());
    out.extend(card.lines().map(String::from));
    if end < lines.len() {
        out.push(String::new());
    }
    out.extend(lines[end..].iter().map(|s| s.to_string()));
    Some(out.join("\n") + "\n")
}

/// "## Wave 12: agent surface (7)" -> "(8)"; a heading without a count is kept as is.
fn bump(h: &str) -> String {
    let Some(open) = h.rfind('(') else {
        return h.into();
    };
    match h[open + 1..]
        .strip_suffix(')')
        .and_then(|n| n.parse::<u32>().ok())
    {
        Some(n) => format!("{}({})", &h[..open], n + 1),
        None => h.into(),
    }
}

fn write(file: &Path, body: &str) -> Result<(), Fail> {
    let tmp = file.with_extension("md.lilith-tmp");
    let fail = |e: std::io::Error| Fail::new(Exit::Internal, format!("{}: {e}", tmp.display()));
    let mut f = std::fs::File::create_new(&tmp).map_err(|e| {
        Fail::new(Exit::Conflict, format!("{}: {e}", tmp.display()))
            .instruct("a leftover temp file from another run; look at it, then remove it")
    })?;
    f.write_all(body.as_bytes()).map_err(fail)?;
    f.sync_all().map_err(fail)?;
    std::fs::rename(&tmp, file).map_err(fail)
}
