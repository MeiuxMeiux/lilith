//! Price table per model, in nano-USD (integers; no float money past parsing). A model's
//! price comes from today's model-list snapshot, else the pinned table; neither means
//! the call is refused before any egress ([`super::GenError::UnknownPrice`]).

use serde_json::Value;

/// Prices for one model in nano-USD (1e-9 USD). Zero means "not charged".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Price {
    pub in_per_token: u64,
    pub out_per_token: u64,
    pub per_image: u64,
    pub per_request: u64,
}

/// Upper-bound cost of one request, rounded up to whole micro-USD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Estimate {
    pub micro_usd: u64,
}

/// A pinned price: (provider id, model id, price). Checked by hand against the
/// provider's price page before adding; the list snapshot wins when it has the model.
pub type Pinned = (&'static str, &'static str, Price);

/// Shipped pinned prices. Empty: list prices only until a product pins a model.
pub const PINNED: &[Pinned] = &[];

/// Today's list price, else the pinned one, else `None` (refuse).
pub fn lookup(
    provider: &str,
    model: &str,
    listed: &[(String, Price)],
    pinned: &[Pinned],
) -> Option<Price> {
    listed
        .iter()
        .find(|(m, _)| m == model)
        .map(|(_, p)| *p)
        .or_else(|| {
            pinned
                .iter()
                .find(|(pr, m, _)| *pr == provider && *m == model)
                .map(|(_, _, p)| *p)
        })
}

fn round_up(nano: u64) -> Estimate {
    Estimate {
        micro_usd: nano.div_ceil(1000),
    }
}

/// Text: prompt tokens over-counted as bytes/3, plus every allowed output token.
pub fn text_estimate(p: &Price, prompt: &str, max_tokens: u32) -> Estimate {
    let input = (prompt.len() as u64).div_ceil(3);
    let nano = input
        .saturating_mul(p.in_per_token)
        .saturating_add(u64::from(max_tokens).saturating_mul(p.out_per_token))
        .saturating_add(p.per_request);
    round_up(nano)
}

/// Images: `n` images plus the per-request fee.
pub fn image_estimate(p: &Price, n: u32) -> Estimate {
    round_up(
        u64::from(n)
            .saturating_mul(p.per_image)
            .saturating_add(p.per_request),
    )
}

/// USD amount (JSON string or number) to nano-USD, rounded up. Negative, absent or
/// unparsable means unknown (`None`): such a model has no usable list price.
pub fn usd_nano(v: &Value) -> Option<u64> {
    match v {
        Value::String(s) => decimal_nano(s.trim()).or_else(|| float_nano(s.trim().parse().ok()?)),
        Value::Number(n) => float_nano(n.as_f64()?),
        _ => None,
    }
}

fn decimal_nano(s: &str) -> Option<u64> {
    let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() && frac.is_empty() || !digits(whole) || !digits(frac) {
        return None;
    }
    let w: u64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let (head, tail) = frac.split_at(frac.len().min(9));
    let mut f: u64 = if head.is_empty() {
        0
    } else {
        head.parse().ok()?
    };
    f = f.checked_mul(10u64.pow(9 - head.len() as u32))?;
    if tail.bytes().any(|b| b != b'0') {
        f += 1;
    }
    w.checked_mul(1_000_000_000)?.checked_add(f)
}

fn float_nano(x: f64) -> Option<u64> {
    let n = (x * 1e9).ceil();
    (x.is_finite() && x >= 0.0 && n < u64::MAX as f64).then_some(n as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_usd_to_nano_rounding_up() {
        assert_eq!(usd_nano(&json!("0.000001")), Some(1_000));
        assert_eq!(usd_nano(&json!("0.0000000001")), Some(1));
        assert_eq!(usd_nano(&json!("2")), Some(2_000_000_000));
        assert_eq!(usd_nano(&json!(0.04)), Some(40_000_000));
        assert_eq!(usd_nano(&json!("-1")), None);
        assert_eq!(usd_nano(&json!("abc")), None);
        assert_eq!(usd_nano(&json!(null)), None);
    }

    #[test]
    fn estimates_round_up_and_list_beats_pinned() {
        let p = Price {
            in_per_token: 1_000,
            out_per_token: 2_000,
            ..Price::default()
        };
        assert_eq!(text_estimate(&p, "abcdef", 10).micro_usd, 22);
        let img = Price {
            per_image: 40_000_000,
            ..Price::default()
        };
        assert_eq!(image_estimate(&img, 2).micro_usd, 80_000);
        let pinned: &[Pinned] = &[("or", "m", img)];
        assert_eq!(lookup("or", "m", &[], pinned), Some(img));
        assert_eq!(lookup("or", "m", &[("m".into(), p)], pinned), Some(p));
        assert_eq!(lookup("other", "m", &[], pinned), None);
    }
}
