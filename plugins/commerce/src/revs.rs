//! Catalog validation and the revision-row inserts (identity rows never change).

use lilith_store::{Conn, Ulid};

use crate::catalog::{ProductRev, VariantRev};
use crate::error::{invalid, CommerceError, Result};
use crate::options::encode;

pub(crate) fn slugish(s: &str, what: &str) -> Result<()> {
    let ok = !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    if ok {
        Ok(())
    } else {
        invalid(format!("bad {what} {s:?}"))
    }
}

pub(crate) fn check_price(r: &VariantRev) -> Result<String> {
    if r.price.cents() < 0 {
        return invalid("price must be >= 0 cents");
    }
    encode(&r.options)
}

pub(crate) fn check_product(r: &ProductRev) -> Result<()> {
    if r.title.trim().is_empty() || r.category.is_empty() || r.tax_group.is_empty() {
        return invalid("title, category and tax_group are required");
    }
    Ok(())
}
pub(crate) fn unknown(kind: &'static str, id: impl ToString) -> CommerceError {
    CommerceError::Unknown {
        kind,
        id: id.to_string(),
    }
}

pub(crate) fn put_product_rev(
    t: &Conn<'_>,
    id: Ulid,
    n: i64,
    r: &ProductRev,
    now: i64,
) -> lilith_store::Result<()> {
    t.execute(
        "INSERT INTO commerce_product_revs
         (product_id, rev, title, category, tax_group, active, set_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        (id, n, &r.title, &r.category, &r.tax_group, r.active, now),
    )
    .map(|_| ())
}

pub(crate) fn put_variant_rev(
    t: &Conn<'_>,
    id: Ulid,
    n: i64,
    opts: &str,
    r: &VariantRev,
    now: i64,
) -> lilith_store::Result<()> {
    t.execute(
        "INSERT INTO commerce_variant_revs (variant_id, rev, options, price_cents, active, set_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        (id, n, opts, r.price.cents(), r.active, now),
    )
    .map(|_| ())
}
