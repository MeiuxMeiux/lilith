//! Q13-02b: `skin.toml` parsing over random text: a valid skeleton with per-line
//! mutations (missing key, wrong type, traversal/absolute/NUL/long values, duplicate and
//! unknown keys). Parse never panics; it returns a typed error, or a manifest whose id,
//! variant, motion and fonts pass the crate's own rules and survive a TOML round trip.
mod prop_gen;
use lilith_skin::{FontCatalog, Manifest, SkinError};
use prop_gen::strs::text;
use prop_gen::{run, Rng};

const FONTS: &str = "[[font]]\nfamily = \"Inter\"\n[[font]]\nfamily = \"Lora\"\n\
                     [[font]]\nfamily = \"JetBrains Mono\"\n";
#[rustfmt::skip]
const BAD: &[&str] = &[
    "../velvet", "..", "/etc/passwd", "C:\\x", "a/b", "a\\b", "a\0b", "\0", "Velvet", "velvet ",
    "", " ", "velvet\u{202e}", "dark ", "DARK", "Inter\0", "inter", "Lora/../x",
];

/// A TOML basic string holding `s` exactly (controls as \u escapes).
fn q(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if c.is_control() => o.push_str(&format!("\\u{:04X}", c as u32)),
            c => o.push(c),
        }
    }
    o + "\""
}

/// A TOML value of the wrong shape: long, hostile, traversal, NUL, int, array, table.
fn bad(r: &mut Rng) -> String {
    match r.below(7) {
        0 => q(&"a".repeat(1 + r.below(5000))),
        1 => q(&text(r)),
        2 => "42".into(),
        3 => "[\"a\"]".into(),
        4 => "{ a = 1 }".into(),
        _ => q(r.pick::<&str>(BAD)),
    }
}

/// `key = <one of goods>` (or a mutation of it) appended to `o`.
fn line(r: &mut Rng, o: &mut String, rate: usize, key: &str, goods: &[&str]) {
    let v = match r.below(rate) {
        0 => return,
        1 | 2 => bad(r),
        _ => q(r.pick::<&str>(goods)),
    };
    o.push_str(&format!("{key} = {v}\n"));
    if r.one_in(rate * 6) {
        o.push_str(&format!("{key} = {}\n", q("dup")));
    }
    if r.one_in(rate * 6) {
        o.push_str("extra = 1\n");
    }
}

fn skin(r: &mut Rng) -> String {
    let (mut o, rate) = (String::new(), if r.one_in(3) { 4 } else { 200 });
    line(r, &mut o, rate, "name", &["Velvet"]);
    line(r, &mut o, rate, "id", &["velvet", "ivory-serif", "a1", "9"]);
    line(r, &mut o, rate, "default_variant", &["dark", "light"]);
    line(r, &mut o, rate, "motion", &["none", "subtle", "lively"]);
    line(
        r,
        &mut o,
        rate,
        "background",
        &["corner-glow", "../x.png", "/etc/x"],
    );
    if !r.one_in(rate) {
        o.push_str("[fonts]\n");
    }
    for k in ["display", "body", "mono"] {
        line(r, &mut o, rate, k, &["Inter", "Lora", "JetBrains Mono"]);
    }
    o
}

#[test]
fn random_skin_toml_is_refused_or_valid() {
    let cat = FontCatalog::from_toml(FONTS).unwrap();
    let ok = std::sync::atomic::AtomicUsize::new(0);
    run("skin_toml", |r| {
        let t = skin(r);
        let m = match Manifest::parse(&t, &cat) {
            Err(SkinError::BadManifest(e)) if !e.is_empty() => return Ok(()),
            // an empty font is `BadManifest("fonts.<field> ...")`, never `UnknownFont("")`
            Err(SkinError::UnknownFont(f)) if !f.trim().is_empty() => return Ok(()),
            Err(e) => return Err(format!("untyped or empty error {e:?}")),
            Ok(m) => m,
        };
        ok.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let id_ok = (1..=48).contains(&m.id.len())
            && m.id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        let fonts = [&m.fonts.display, &m.fonts.body, &m.fonts.mono];
        let ok = id_ok
            && matches!(m.default_variant.as_str(), "dark" | "light")
            && matches!(m.motion.as_str(), "none" | "subtle" | "lively")
            && fonts.iter().all(|f| cat.contains(f));
        if !ok {
            return Err(format!("accepted invalid manifest {m:?}\n{t}"));
        }
        let back = toml::to_string(&m).map_err(|e| e.to_string())?;
        (Manifest::parse(&back, &cat).ok().as_ref() == Some(&m))
            .then_some(())
            .ok_or_else(|| format!("round trip changed {m:?}"))
    });
    let n = ok.into_inner();
    eprintln!("skin_toml: {n} accepted");
    assert!(n > 0, "generator never produced a valid skin manifest");
}

const GOOD: &str = "name = \"Velvet\"\nid = \"velvet\"\ndefault_variant = \"dark\"\n\
                    motion = \"none\"\nbackground = \"corner-glow\"\n[fonts]\n\
                    display = \"Inter\"\nbody = \"Lora\"\nmono = \"JetBrains Mono\"\n";

/// `GOOD` with `from` -> `to` parsed: the manifest or the refusal.
fn edit(from: &str, to: &str) -> Result<Manifest, SkinError> {
    let cat = FontCatalog::from_toml(FONTS).unwrap();
    Manifest::parse(&GOOD.replacen(from, to, 1), &cat)
}

#[test]
fn id_over_plugin_cap_is_refused() {
    let id = |n: usize| format!("id = \"{}\"", "a".repeat(n));
    let e = edit("id = \"velvet\"", &id(49)).unwrap_err();
    assert!(matches!(e, SkinError::BadManifest(e) if e.contains("48")));
    assert!(edit("id = \"velvet\"", &id(48)).is_ok() && edit("", "").is_ok());
}

#[test]
fn empty_font_names_its_field() {
    let fields = [
        ("\"Inter\"", "display"),
        ("\"Lora\"", "body"),
        ("\"JetBrains Mono\"", "mono"),
    ];
    for ((from, field), empty) in fields.iter().flat_map(|f| [(f, "\"\""), (f, "\" \"")]) {
        let want = SkinError::BadManifest(format!("fonts.{field} must not be empty"));
        assert_eq!(edit(from, empty).unwrap_err(), want);
    }
}
