//! Read models: a product as of now (newest revisions) and a variant resolved for sale.

use lilith_pay::Money;
use lilith_store::{Conn, FromRow, Row, Ulid};

use crate::options::{decode, Options};

/// A variant as of its newest revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    pub id: Ulid,
    pub sku: String,
    pub rev: i64,
    pub options: Options,
    pub price: Money,
    pub active: bool,
}

/// A product as of its newest revision, with every variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    pub id: Ulid,
    pub slug: String,
    pub rev: i64,
    pub title: String,
    pub category: String,
    pub tax_group: String,
    pub active: bool,
    pub variants: Vec<Variant>,
}

impl Product {
    /// Sellable = the product is active and has at least one active variant.
    pub fn sellable(&self) -> bool {
        self.active && self.variants.iter().any(|v| v.active)
    }
}

/// A variant joined with its product, newest revisions of both: what a sale copies.
#[derive(Debug, Clone)]
pub(crate) struct ForSale {
    pub sku: String,
    pub title: String,
    pub category: String,
    pub tax_group: String,
    pub options: String,
    pub unit_cents: i64,
    pub sellable: bool,
}

impl FromRow for ForSale {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            sku: r.get(0)?,
            title: r.get(1)?,
            category: r.get(2)?,
            tax_group: r.get(3)?,
            options: r.get(4)?,
            unit_cents: r.get(5)?,
            sellable: r.get(6)?,
        })
    }
}

const NEWEST_P: &str =
    "pr.rev = (SELECT MAX(rev) FROM commerce_product_revs WHERE product_id = p.id)";
const NEWEST_V: &str =
    "vr.rev = (SELECT MAX(rev) FROM commerce_variant_revs WHERE variant_id = v.id)";

pub(crate) fn for_sale(t: &Conn<'_>, variant: Ulid) -> lilith_store::Result<Option<ForSale>> {
    let sql = format!(
        "SELECT v.sku, pr.title, pr.category, pr.tax_group, vr.options, vr.price_cents,
                pr.active AND vr.active
         FROM commerce_variants v
         JOIN commerce_products p ON p.id = v.product_id
         JOIN commerce_product_revs pr ON pr.product_id = p.id AND {NEWEST_P}
         JOIN commerce_variant_revs vr ON vr.variant_id = v.id AND {NEWEST_V}
         WHERE v.id = ?1"
    );
    t.opt(&sql, [variant])
}

/// (newest rev, slug) of a product, or None if unknown.
pub(crate) fn latest_product(
    t: &Conn<'_>,
    id: Ulid,
) -> lilith_store::Result<Option<(i64, String)>> {
    t.opt(
        "SELECT MAX(r.rev), p.slug FROM commerce_products p
         JOIN commerce_product_revs r ON r.product_id = p.id WHERE p.id = ?1 GROUP BY p.id",
        [id],
    )
}

pub(crate) fn product_view(t: &Conn<'_>, id: Ulid) -> lilith_store::Result<Option<Product>> {
    let Some((rev, slug)) = latest_product(t, id)? else {
        return Ok(None);
    };
    let (title, category, tax_group, active) = t.one::<(String, String, String, bool)>(
        "SELECT title, category, tax_group, active FROM commerce_product_revs
         WHERE product_id = ?1 AND rev = ?2",
        (id, rev),
    )?;
    let ids = t.all::<(Ulid, String)>(
        "SELECT id, sku FROM commerce_variants WHERE product_id = ?1 ORDER BY sku",
        [id],
    )?;
    let mut variants = Vec::with_capacity(ids.len());
    for (vid, sku) in ids {
        let (rev, options, cents, active) = t.one::<(i64, String, i64, bool)>(
            "SELECT rev, options, price_cents, active FROM commerce_variant_revs
             WHERE variant_id = ?1 ORDER BY rev DESC LIMIT 1",
            [vid],
        )?;
        variants.push(Variant {
            id: vid,
            sku,
            rev,
            options: decode(&options),
            price: Money(cents),
            active,
        });
    }
    Ok(Some(Product {
        id,
        slug,
        rev,
        title,
        category,
        tax_group,
        active,
        variants,
    }))
}
