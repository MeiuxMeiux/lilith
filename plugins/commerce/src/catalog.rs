//! Catalog: products with variants. Identity rows (slug, sku) never change; every edit
//! is a new revision row and the newest revision wins. Sold data is never updated.

use lilith_pay::Money;
use lilith_store::{Conn, Ulid};

use crate::error::{refuse, CommerceError, Result, Tx};
use crate::model::Commerce;
use crate::options::Options;
use crate::view::{latest_product, product_view, Product};

/// A product's editable fields; each edit stores all of them as a new revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductRev {
    pub title: String,
    pub category: String,
    pub tax_group: String,
    pub active: bool,
}

/// A variant's editable fields; each edit stores all of them as a new revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantRev {
    pub options: Options,
    pub price: Money,
    pub active: bool,
}

pub(crate) use crate::revs::{
    check_price, check_product, put_product_rev, put_variant_rev, slugish, unknown,
};

impl Commerce {
    /// A new product (revision 1). Not sellable until it has an active variant.
    pub fn add_product(&self, slug: &str, rev: &ProductRev) -> Result<Ulid> {
        self.store.write(|t| self.add_product_in(t, slug, rev))?
    }

    /// Store `rev` as the product's next revision; returns its number.
    pub fn edit_product(&self, id: Ulid, rev: &ProductRev) -> Result<i64> {
        self.store.write(|t| self.edit_product_in(t, id, rev))?
    }

    /// A new variant of `product` (revision 1). The sku is unique across the catalog.
    pub fn add_variant(&self, product: Ulid, sku: &str, rev: &VariantRev) -> Result<Ulid> {
        self.store
            .write(|t| self.add_variant_in(t, product, sku, rev))?
    }

    /// Store `rev` as the variant's next revision (e.g. a price change); returns its number.
    pub fn edit_variant(&self, id: Ulid, rev: &VariantRev) -> Result<i64> {
        self.store.write(|t| self.edit_variant_in(t, id, rev))?
    }

    /// [`Commerce::add_product`] inside the caller's write transaction.
    pub(crate) fn add_product_in(&self, t: &Conn<'_>, slug: &str, rev: &ProductRev) -> Tx<Ulid> {
        refuse!(slugish(slug, "slug"));
        refuse!(check_product(rev));
        let now = refuse!(self.now());
        let taken =
            t.opt::<(String,)>("SELECT id FROM commerce_products WHERE slug = ?1", [slug])?;
        if taken.is_some() {
            return Ok(Err(CommerceError::Duplicate(format!("slug {slug}"))));
        }
        let id = Ulid::new();
        t.execute(
            "INSERT INTO commerce_products (id, slug, created_ms) VALUES (?1, ?2, ?3)",
            (id, slug, now),
        )?;
        put_product_rev(t, id, 1, rev, now)?;
        Ok(Ok(id))
    }

    pub(crate) fn edit_product_in(&self, t: &Conn<'_>, id: Ulid, rev: &ProductRev) -> Tx<i64> {
        refuse!(check_product(rev));
        let now = refuse!(self.now());
        let Some((n, _)) = latest_product(t, id)? else {
            return Ok(Err(unknown("product", id)));
        };
        put_product_rev(t, id, n + 1, rev, now)?;
        Ok(Ok(n + 1))
    }

    pub(crate) fn add_variant_in(
        &self,
        t: &Conn<'_>,
        product: Ulid,
        sku: &str,
        rev: &VariantRev,
    ) -> Tx<Ulid> {
        refuse!(slugish(sku, "sku"));
        let opts = refuse!(check_price(rev));
        let now = refuse!(self.now());
        if latest_product(t, product)?.is_none() {
            return Ok(Err(unknown("product", product)));
        }
        let taken = t.opt::<(String,)>("SELECT id FROM commerce_variants WHERE sku = ?1", [sku])?;
        if taken.is_some() {
            return Ok(Err(CommerceError::Duplicate(format!("sku {sku}"))));
        }
        let id = Ulid::new();
        t.execute(
            "INSERT INTO commerce_variants (id, product_id, sku, created_ms) VALUES (?1, ?2, ?3, ?4)",
            (id, product, sku, now),
        )?;
        put_variant_rev(t, id, 1, &opts, rev, now)?;
        Ok(Ok(id))
    }

    pub(crate) fn edit_variant_in(&self, t: &Conn<'_>, id: Ulid, rev: &VariantRev) -> Tx<i64> {
        let opts = refuse!(check_price(rev));
        let now = refuse!(self.now());
        let n = t.opt::<(i64,)>(
            "SELECT MAX(rev) FROM commerce_variant_revs WHERE variant_id = ?1 HAVING COUNT(*) > 0",
            [id],
        )?;
        let Some((n,)) = n else {
            return Ok(Err(unknown("variant", id)));
        };
        put_variant_rev(t, id, n + 1, &opts, rev, now)?;
        Ok(Ok(n + 1))
    }

    /// The product as of now (newest revisions), with all its variants.
    pub fn product(&self, id: Ulid) -> Result<Product> {
        self.store
            .read(|t| product_view(t, id))?
            .ok_or_else(|| unknown("product", id))
    }
}
