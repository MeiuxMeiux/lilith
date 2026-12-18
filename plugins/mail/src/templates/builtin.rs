//! Built-in templates. Samples use the fictional product "Nocturne".

use super::{MailBlock as B, Template, Var};

pub const WELCOME: &str = "welcome";
pub const RECEIPT: &str = "receipt";

fn s(x: &str) -> String {
    x.to_string()
}

fn welcome() -> Template {
    Template {
        id: s(WELCOME),
        subject: s("Welcome to {{ product }}, {{ name }}"),
        vars: vec![
            Var::new("name", true, "Rowan"),
            Var::new("confirm_url", true, "https://nocturne.example/confirm/sample"),
        ],
        blocks: vec![
            B::Heading(s("Welcome, {{ name }}")),
            B::Paragraph(s(
                "Thanks for joining {{ product }}. Confirm your address to finish setting up your account.",
            )),
            B::Button {
                label: s("Confirm email"),
                href: s("{{ confirm_url }}"),
            },
            B::Divider,
            B::Small(s("If you did not sign up for {{ product }}, you can ignore this message.")),
        ],
    }
}

fn receipt() -> Template {
    Template {
        id: s(RECEIPT),
        subject: s("Your {{ product }} receipt {{ order_id }}"),
        vars: vec![
            Var::new("name", true, "Rowan"),
            Var::new("order_id", true, "NOC-1042"),
            Var::new("amount", true, "$12.00"),
            Var::new(
                "receipt_url",
                true,
                "https://nocturne.example/orders/NOC-1042",
            ),
            Var::new("note", false, "Thanks for supporting the night shift."),
        ],
        blocks: vec![
            B::Heading(s("Receipt {{ order_id }}")),
            B::Paragraph(s(
                "Hi {{ name }}, we received your payment of {{ amount }}.",
            )),
            B::Paragraph(s("{{ note }}")),
            B::Button {
                label: s("View receipt"),
                href: s("{{ receipt_url }}"),
            },
            B::Divider,
            B::Small(s("Questions about this order? Reply to this email.")),
        ],
    }
}

/// Every built-in template, in a fixed order.
pub fn builtins() -> Vec<Template> {
    vec![welcome(), receipt()]
}
