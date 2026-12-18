//! JSON bodies of the staff catalog routes ([`crate::web_admin`]).

use lilith_pay::Money;
use serde::Deserialize;

use crate::{Options, ProductRev, VariantRev};

#[derive(Deserialize)]
pub(crate) struct Prod {
    #[serde(default)]
    pub slug: String,
    pub title: String,
    pub category: String,
    pub tax_group: String,
    pub active: bool,
}

impl Prod {
    pub fn rev(&self) -> ProductRev {
        ProductRev {
            title: self.title.clone(),
            category: self.category.clone(),
            tax_group: self.tax_group.clone(),
            active: self.active,
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct Var {
    #[serde(default)]
    pub sku: String,
    #[serde(default)]
    pub options: Options,
    pub price_cents: i64,
    pub active: bool,
}

impl Var {
    pub fn rev(&self) -> VariantRev {
        VariantRev {
            options: self.options.clone(),
            price: Money(self.price_cents),
            active: self.active,
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct Stock {
    pub receive: Option<u32>,
    pub adjust: Option<i64>,
    pub reason: String,
}
