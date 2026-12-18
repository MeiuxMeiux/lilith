//! The provisioning plan: buckets, one scoped token per bucket, lifecycle rules.
//! Pure data; nothing here talks to a provider.

use super::json::{obj, render, s, J};
use super::rules::{product_slug, validate_bucket};
use super::Result;

/// The four buckets every product gets, in plan order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BucketKind {
    /// Public, immutable media.
    Media,
    /// Installers and downloads.
    Dl,
    /// Private backups (ciphertext).
    Backups,
    /// Private uploads awaiting review.
    Private,
}

impl BucketKind {
    /// All kinds, in plan order.
    pub const ALL: [BucketKind; 4] = [Self::Media, Self::Dl, Self::Backups, Self::Private];

    /// The name suffix (without the dash).
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Media => "media",
            Self::Dl => "dl",
            Self::Backups => "backups",
            Self::Private => "private",
        }
    }

    /// Whether objects are publicly readable (via the bucket's custom domain).
    pub fn public(self) -> bool {
        matches!(self, Self::Media | Self::Dl)
    }

    fn lifecycle(self) -> Vec<J> {
        let rule = |id: &str, prefix: &str, action: &str, days: u64| {
            obj([
                ("id", s(id)),
                ("prefix", s(prefix)),
                ("action", s(action)),
                ("days", J::Num(days)),
            ])
        };
        let mut v = vec![
            rule("tmp-expire", "tmp/", "expire", 1),
            rule("multipart-abort", "", "abort-incomplete-multipart", 1),
        ];
        match self {
            Self::Media => {}
            Self::Dl => v.push(obj([
                ("id", s("installers-keep")),
                ("keep_last_per_channel", J::Num(5)),
                ("keep_tagged_stable", J::Bool(true)),
            ])),
            Self::Backups => v.push(obj([
                ("id", s("backups-retain")),
                ("daily", J::Num(7)),
                ("weekly", J::Num(4)),
                ("monthly", J::Num(6)),
            ])),
            Self::Private => v.push(rule("rejected-expire", "rejected/", "expire", 30)),
        }
        v
    }
}

/// One bucket in the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BucketPlan {
    pub kind: BucketKind,
    pub name: String,
    /// Name of the per-bucket scoped token a human must mint.
    pub token: String,
}

/// What a human must create and approve. Built by [`plan`]; never applied here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub product: String,
    pub buckets: Vec<BucketPlan>,
}

/// Validate `product` and derive its four buckets; every derived name is checked.
pub fn plan(product: &str) -> Result<Plan> {
    let slug = product_slug(product)?;
    let mut buckets = Vec::with_capacity(4);
    for kind in BucketKind::ALL {
        let name = format!("{slug}-{}", kind.suffix());
        validate_bucket(&name)?;
        let token = format!("{name}-rw");
        buckets.push(BucketPlan { kind, name, token });
    }
    Ok(Plan {
        product: slug,
        buckets,
    })
}

impl Plan {
    /// Deterministic JSON (sorted keys, stable bucket order, trailing newline).
    pub fn to_json(&self) -> String {
        let buckets = self.buckets.iter().map(|b| {
            obj([
                ("name", s(&b.name)),
                ("kind", s(b.kind.suffix())),
                ("public", J::Bool(b.kind.public())),
                ("lifecycle", J::Arr(b.kind.lifecycle())),
                (
                    "token",
                    obj([
                        ("name", s(&b.token)),
                        ("bucket", s(&b.name)),
                        ("scope", J::Arr(vec![s("object:read"), s("object:write")])),
                        ("list", J::Bool(false)),
                    ]),
                ),
            ])
        });
        render(&obj([
            ("product", s(&self.product)),
            ("needs_human", J::Bool(true)),
            ("buckets", J::Arr(buckets.collect())),
        ]))
    }
}
