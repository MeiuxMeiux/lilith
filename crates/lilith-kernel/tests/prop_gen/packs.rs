//! Pack archives: a random valid Nocturne sections pack, and one hostile twist on it
//! with the typed refusals that twist may earn.
use std::sync::OnceLock;

use lilith_kernel::packs::{MAX_FILE, MAX_FILES};

pub use super::want::Want;
use super::zipw::{build, deflated, eocd_count_at, stored, E};
use super::Rng;

const WORDS: &[&str] = &["night", "falls", "Nocturne", "moon", "hush", "1", "-", " "];
#[rustfmt::skip]
const SLIP: &[&str] = &[
    "../x", "files/../../x", "/etc/x", "/files/a", "files/./a", "files//a", "C:/x", "c:\\x",
    "files\\..\\x", "files/a\0b", "\0", "..", "files/..", ".", "./files/a", "files/a/../../b",
];
#[rustfmt::skip]
const UNI: &[&str] = &["ночь", "夜", "\u{1f319}", "e\u{301}", "\u{202e}gpj", "\u{200b}", "nuit à"];
/// SEC1-U2 markup bypasses (named entity, form feed, unquoted / CSS refs): each refused.
#[rustfmt::skip]
const MARKUP: &[(&str, &str)] = &[
    ("m.html", "<a href=\"java&Tab;script:go()\">x</a>"), ("m.html", "<a href=java&NewLine;script&colon;x>x</a>"),
    ("m.html", "<img src=a.png\x0conerror=go()>"), ("m.html", "<img src=https://x.test/a.png>"),
    ("m.html", "<link rel=stylesheet href=//x.test/a.css>"), ("a.css", "@import 'https://x.test/a.css';"),
    ("a.css", "a{background:url( http://x.test/a )}"), ("i.svg", "<svg><image href=https://x.test/a />"),
    ("i.svg", "<svg><image\x0chref=\"a.png\"/></svg>"), ("m.html", "<img srcset=\"a 1x, //x.test/b 2x\">"),
];

fn text(r: &mut Rng) -> String {
    let n = 1 + r.below(6);
    let words: Vec<&str> = (0..n).map(|_| *r.pick(WORDS)).collect();
    format!("title = \"{}\"\nlayout = \"split\"\n", words.join(" "))
}

/// pack.toml + 1..=4 payload files, as (name, bytes).
/// (name, bytes) in archive order.
pub type Files = Vec<(String, Vec<u8>)>;

pub fn valid(r: &mut Rng) -> Files {
    let id = format!("nocturne-{}", r.below(1000));
    let m = format!(
        "id = \"{id}\"\nversion = \"1.0.{}\"\nkind = \"sections\"\nname = \"Nocturne\"\n",
        r.below(9)
    );
    let mut out = vec![("pack.toml".to_string(), m.into_bytes())];
    for i in 0..1 + r.below(4) {
        out.push((format!("files/s{i}.toml"), text(r).into_bytes()));
    }
    out
}

pub fn entries(r: &mut Rng, files: &[(String, Vec<u8>)]) -> Vec<E> {
    let pick = |r: &mut Rng, n: &str, b: &[u8]| {
        if r.one_in(2) {
            stored(n, b)
        } else {
            deflated(n, b)
        }
    };
    files.iter().map(|(n, b)| pick(r, n, b)).collect()
}

/// 32 MiB of zeros deflated once (about 32 KiB): the lying-size bomb payload.
fn big_bomb() -> &'static E {
    static B: OnceLock<E> = OnceLock::new();
    B.get_or_init(|| deflated("files/bomb.toml", &vec![0u8; 32 << 20]))
}

/// A valid pack with one hostile twist, and what it may end as.
pub fn hostile(r: &mut Rng) -> (Vec<u8>, Want, &'static str) {
    let v = valid(r);
    let mut es = entries(r, &v);
    let at = r.below(es.len() + 1);
    let (want, what) = match r.below(12) {
        0 => {
            es.insert(at, stored(r.pick::<&str>(SLIP), b"x = 1\n"));
            (Want::Traversal, "slip")
        }
        1 => {
            let mut s = stored("files/link", b"../../../../etc/passwd");
            s.mode = 0o120_777;
            es.insert(at, s);
            (Want::Symlink, "symlink")
        }
        2 => {
            let dup = es[r.below(es.len())].clone();
            es.insert(at, dup);
            (Want::Duplicate, "duplicate")
        }
        3 => {
            let mut s = stored("files/huge.toml", b"x = 1\n");
            s.size = MAX_FILE as u32 + 1 + (r.next() as u32 % (u32::MAX - MAX_FILE as u32 - 2));
            es.insert(at, s);
            (Want::TooLarge, "declared size")
        }
        4 => {
            let n = 4097 + r.below(MAX_FILE as usize - 4096);
            es.insert(at, deflated("files/zeros.toml", &vec![b' '; n]));
            (Want::Ratio, "ratio bomb")
        }
        5 => {
            let mut b = big_bomb().clone();
            b.size = r.below(4096) as u32;
            es.insert(at, b);
            (Want::Ratio, "lying bomb")
        }
        6 => {
            let v = valid(r);
            let inner = build(&entries(r, &v));
            es.insert(at, stored("files/inner.zip", &inner));
            (Want::Ok, "nested zip")
        }
        7 => {
            let name = format!("files/{}{}.toml", r.pick(UNI), r.pick(UNI));
            es.insert(at, stored(&name, text(r).as_bytes()));
            (Want::Ok, "unicode name")
        }
        8 => {
            let extra = MAX_FILES + 1 - es.len() + r.below(40);
            es.extend((0..extra).map(|i| stored(&format!("files/m{i}.toml"), b"x = 1\n")));
            (Want::TooMany, "entry cap")
        }
        9 => {
            let mut z = build(&es);
            let at = eocd_count_at(&z);
            z.splice(at..at + 4, [0xff; 4]);
            return (z, Want::Zip, "lying end record");
        }
        10 => {
            let (name, body) = r.pick(MARKUP);
            es.insert(at, stored(&format!("files/{name}"), body.as_bytes()));
            (Want::Markup, "markup bypass")
        }
        _ => {
            let mut z = build(&es);
            z.truncate(r.below(z.len()));
            return (z, Want::Zip, "truncated");
        }
    };
    (build(&es), want, what)
}
