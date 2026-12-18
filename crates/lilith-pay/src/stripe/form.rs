//! Form bodies for the Stripe API (`application/x-www-form-urlencoded`, bracket keys).
use super::driver::Item;
use crate::driver::PaymentId;
use crate::money::{Currency, Money};

/// Percent-encode one form component (RFC 3986 unreserved kept, space as `%20`).
fn esc(s: &str, out: &mut String) {
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
}

/// `k=v&k=v` with every key and value encoded.
pub fn encode(pairs: &[(String, String)]) -> String {
    let mut out = String::new();
    for (i, (k, v)) in pairs.iter().enumerate() {
        if i > 0 {
            out.push('&');
        }
        esc(k, &mut out);
        out.push('=');
        esc(v, &mut out);
    }
    out
}

fn kv(k: impl Into<String>, v: impl Into<String>) -> (String, String) {
    (k.into(), v.into())
}

/// Checkout Session fields: one-time payment, amounts in cents, our id as the reference.
pub(crate) fn checkout(
    id: &PaymentId,
    items: &[Item],
    currency: Currency,
    order_ref: &str,
    urls: (&str, &str),
) -> Vec<(String, String)> {
    let cur = currency.code().to_ascii_lowercase();
    let mut f = vec![
        kv("mode", "payment"),
        kv("client_reference_id", &id.0),
        kv("success_url", urls.0),
        kv("cancel_url", urls.1),
        kv("metadata[order_ref]", order_ref),
        kv("payment_intent_data[metadata][payment_id]", &id.0),
    ];
    for (i, it) in items.iter().enumerate() {
        let p = format!("line_items[{i}]");
        f.push(kv(format!("{p}[price_data][currency]"), &cur));
        f.push(kv(
            format!("{p}[price_data][unit_amount]"),
            it.unit.cents().to_string(),
        ));
        f.push(kv(format!("{p}[price_data][product_data][name]"), &it.name));
        f.push(kv(format!("{p}[quantity]"), it.qty.to_string()));
    }
    f
}

/// Refund fields: the payment intent and the amount in cents (partial or full).
pub(crate) fn refund(intent: &str, amount: Money, id: &PaymentId) -> Vec<(String, String)> {
    vec![
        kv("payment_intent", intent),
        kv("amount", amount.cents().to_string()),
        kv("metadata[payment_id]", &id.0),
    ]
}
