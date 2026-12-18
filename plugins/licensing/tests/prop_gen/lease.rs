//! Leases: random field values (quotes, escapes, control chars, unicode, extreme
//! integers) and signed-but-not-canonical bodies (type swaps, reorders, whitespace,
//! escapes, extra/missing/duplicate fields) that must all come back Malformed.
use licensing::Lease;

use super::fields::reorder;
use super::Rng;

pub const PRODUCT: &str = "Nocturne";
pub const NOW: i64 = 1_790_000_000;

#[rustfmt::skip]
const PIECES: &[&str] = &[
    "", "a", "Nocturne", "studio", "device-a", "\"", "\\", "/", "\n", "\t", "\0", "\u{1f}",
    "\u{7f}", "\u{a0}", "\u{2028}", "\u{202e}", "\u{feff}", "\u{1f319}", "ночь", "\\u0041",
    "\",\"seats\":9999,\"x\":\"", "}", "{", ":", ",", "\nsig:", "sig:00",
];

pub fn text(r: &mut Rng) -> String {
    (0..r.below(5)).map(|_| *r.pick(PIECES)).collect()
}

pub fn int(r: &mut Rng) -> i64 {
    match r.below(6) {
        0 => *r.pick(&[0, -1, 1, i64::MIN, i64::MAX, i64::MAX - 600, i64::MIN + 600]),
        1 => r.next() as i64,
        _ => NOW + (r.next() % 200_000_000) as i64 - 100_000_000,
    }
}

pub fn small(r: &mut Rng) -> u32 {
    match r.below(3) {
        0 => *r.pick(&[0, 1, 7, u32::MAX]),
        1 => r.next() as u32,
        _ => r.below(60) as u32,
    }
}

pub fn lease(r: &mut Rng) -> Lease {
    let issued = int(r);
    let expires = if r.one_in(4) {
        int(r)
    } else {
        issued.saturating_add(r.below(90 * 86_400) as i64)
    };
    Lease {
        device: text(r),
        expires,
        grace_days: small(r),
        issued,
        key_id: text(r),
        plan: text(r),
        product: if r.one_in(5) { text(r) } else { PRODUCT.into() },
        seats: small(r),
    }
}

/// A clock reading that lands near one of the lease's boundaries, or anywhere.
pub fn now_for(r: &mut Rng, l: &Lease) -> i64 {
    let edge = *r.pick(&[
        l.issued.saturating_sub(600),
        l.expires.saturating_add(600),
        l.grace_end().saturating_add(600),
    ]);
    match r.below(3) {
        0 => int(r),
        _ => edge.saturating_add(r.below(5) as i64 - 2),
    }
}

/// The canonical body made non-canonical in one way; parse must refuse it.
pub fn twist(r: &mut Rng, l: &Lease) -> (String, &'static str) {
    let c = l.canonical();
    let key = *r.pick(&[
        "\"expires\":",
        "\"grace_days\":",
        "\"issued\":",
        "\"seats\":",
    ]);
    let skey = *r.pick(&["\"device\":", "\"key_id\":", "\"plan\":", "\"product\":"]);
    let at = c.find(key).unwrap() + key.len();
    let sat = c.find(skey).unwrap() + skey.len();
    let num_end = at + c[at..].find([',', '}']).unwrap();
    let mut s = c.clone();
    let what = match r.below(11) {
        0 => {
            let swap = *r.pick(&[
                "\"1\"", "1.0", "1e3", "null", "[]", "{}", "true", "-0", "007",
            ]);
            s.replace_range(at..num_end, swap);
            "int type swap"
        }
        1 => {
            s.insert_str(
                sat,
                r.pick::<&str>(&["0,\"\":", "null,\"_\":", "[\"x\"],\"_\":"]),
            );
            "string type swap"
        }
        2 => {
            s.insert(at, ' ');
            "whitespace"
        }
        3 => {
            s.insert_str(s.len() - 1, ",\"extra\":1");
            "extra field"
        }
        4 => {
            s.insert_str(s.len() - 1, &format!(",{key}0"));
            "duplicate field"
        }
        5 => {
            let start = c[..at - key.len()].rfind([',', '{']).unwrap() + 1;
            let cut = if c.as_bytes()[num_end] == b',' {
                num_end + 1
            } else {
                num_end
            };
            s.replace_range(start..cut, "");
            "missing field"
        }
        6 => {
            s.insert_str(sat + 1, "\\u0041");
            "escaped ascii"
        }
        7 => {
            s.insert(0, *r.pick(&[' ', '\u{feff}', '[']));
            "leading junk"
        }
        8 => {
            s.push(*r.pick(&[' ', '\n', '}', '\0']));
            "trailing junk"
        }
        9 => {
            s = format!("{{{}}}", reorder(&c[1..c.len() - 1]));
            if s == c {
                s.insert(1, ' ');
            }
            "key order"
        }
        _ => {
            s.insert(at, '+');
            "plus sign"
        }
    };
    (s, what)
}
