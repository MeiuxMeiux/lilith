//! The commerce-owned receipt templates (registered through the mail `Mailer` API; the
//! mail plugin's built-ins are untouched). Samples use the fictional product "Nocturne".

use lilith_plugin_mail::templates::{MailBlock as B, Template, Var};

/// Template id of the paid receipt.
pub const PAID: &str = "commerce-receipt";
/// Template id of the refund receipt.
pub const REFUND: &str = "commerce-refund";

fn s(x: &str) -> String {
    x.to_string()
}

fn tpl(id: &str, subject: &str, head: &str, lead: &str) -> Template {
    let v = |n: &str, sample: &str| Var::new(n, true, sample);
    Template {
        id: s(id),
        subject: s(subject),
        vars: vec![
            v("order_ref", "01JNOCTURNE0000000000000000"),
            v(
                "lines",
                "2 x Nocturne Tee (size M) [NOC-TEE-M] at USD 25.00 = USD 50.00",
            ),
            v("subtotal", "USD 50.00"),
            v("discount", "USD 0.00"),
            v("tax", "USD 4.13"),
            v("shipping", "USD 6.00"),
            v("total", "USD 60.13"),
        ],
        blocks: vec![
            B::Heading(s(head)),
            B::Paragraph(s(lead)),
            B::Paragraph(s("{{ lines }}")),
            B::Divider,
            B::Paragraph(s("Subtotal: {{ subtotal }}")),
            B::Paragraph(s("Discount: {{ discount }}")),
            B::Paragraph(s("Tax: {{ tax }}")),
            B::Paragraph(s("Shipping: {{ shipping }}")),
            B::Paragraph(s("Total: {{ total }}")),
            B::Divider,
            B::Small(s(
                "Keep this message as your receipt for order {{ order_ref }}.",
            )),
        ],
    }
}

/// The two commerce receipt templates.
pub fn templates() -> Vec<Template> {
    vec![
        tpl(
            PAID,
            "Your {{ product }} receipt {{ order_ref }}",
            "Receipt {{ order_ref }}",
            "Thank you. We received your payment for this order.",
        ),
        tpl(
            REFUND,
            "Your {{ product }} refund {{ order_ref }}",
            "Refund {{ order_ref }}",
            "Your payment for this order was refunded in full.",
        ),
    ]
}
