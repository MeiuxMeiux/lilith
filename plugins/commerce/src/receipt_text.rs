//! Receipt text: integer cents formatted, snapshot lines, template variables.

use std::collections::BTreeMap;

use lilith_pay::Money;

use super::Receipt;
use crate::read::SaleLine;

/// `USD 12.05` from 1205 cents. Integer arithmetic only.
pub fn money(currency: &str, m: Money) -> String {
    let c = m.cents();
    let sign = if c < 0 { "-" } else { "" };
    let a = c.unsigned_abs();
    format!("{currency} {sign}{}.{:02}", a / 100, a % 100)
}

pub(super) fn line(currency: &str, l: &SaleLine) -> String {
    let opts: Vec<String> = l.options.iter().map(|(k, v)| format!("{k} {v}")).collect();
    let opts = if opts.is_empty() {
        String::new()
    } else {
        format!(" ({})", opts.join(", "))
    };
    let sum = Money(l.unit.cents().saturating_mul(l.qty));
    let (unit, sum) = (money(currency, l.unit), money(currency, sum));
    format!(
        "{} x {}{opts} [{}] at {unit} = {sum}",
        l.qty, l.title, l.sku
    )
}

impl Receipt {
    /// Mail idempotency key: one receipt per order and kind, ever.
    pub fn idem_key(&self) -> String {
        format!("commerce-receipt:{}:{}", self.order, self.kind.as_str())
    }

    /// The member id when a member bought; guests have none.
    pub fn member(&self) -> Option<&str> {
        self.buyer.strip_prefix("member:")
    }

    /// Template variables (names match the host's receipt templates).
    pub fn vars(&self) -> BTreeMap<String, String> {
        [
            ("order_ref", self.order.to_string()),
            ("lines", self.lines.join("; ")),
            ("subtotal", self.subtotal.clone()),
            ("discount", self.discount.clone()),
            ("tax", self.tax.clone()),
            ("shipping", self.shipping.clone()),
            ("total", self.total.clone()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
    }
}
