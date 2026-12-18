//! Routing: a matrix maps a product category to an ordered list of provider ids.
//! A provider is configuration (id, driver slug, enabled, categories); lanes never mix,
//! so a provider only serves categories it lists, whatever the matrix says.
use crate::driver::{Driver, Op};
use crate::error::{codes, PayError};
use crate::money::{Currency, Money};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provider {
    pub id: String,
    pub driver: String,
    pub enabled: bool,
    pub categories: Vec<String>,
}

impl Provider {
    pub fn serves(&self, category: &str) -> bool {
        self.categories.iter().any(|c| c == category)
    }
}

/// category -> ordered provider ids (first is preferred).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Matrix {
    pub lanes: BTreeMap<String, Vec<String>>,
}

impl Matrix {
    pub fn lane(mut self, category: &str, providers: &[&str]) -> Self {
        let ids = providers.iter().map(|p| (*p).to_owned()).collect();
        self.lanes.insert(category.to_owned(), ids);
        self
    }
}

/// Providers (config) + drivers (code) + the matrix.
#[derive(Debug, Default)]
pub struct Router {
    pub matrix: Matrix,
    providers: BTreeMap<String, Provider>,
    drivers: BTreeMap<String, Arc<dyn Driver>>,
}

impl Router {
    pub fn new(matrix: Matrix) -> Self {
        Router {
            matrix,
            ..Self::default()
        }
    }
    pub fn provider(&mut self, p: Provider) -> &mut Self {
        self.providers.insert(p.id.clone(), p);
        self
    }
    pub fn driver(&mut self, d: Arc<dyn Driver>) -> &mut Self {
        self.drivers.insert(d.slug().to_owned(), d);
        self
    }

    /// The driver behind one provider, refusing with a typed error if the provider is
    /// unknown, disabled, has no driver, or the driver lacks `op`.
    pub fn driver_for(&self, provider_id: &str, op: Op) -> Result<&Arc<dyn Driver>, PayError> {
        let p = self.providers.get(provider_id).ok_or_else(|| {
            PayError::new(codes::UNCONFIGURED, format!("no provider {provider_id}"))
        })?;
        if !p.enabled {
            return Err(PayError::new(
                codes::DISABLED,
                format!("provider {provider_id} is disabled"),
            ));
        }
        let d = self
            .drivers
            .get(&p.driver)
            .ok_or_else(|| PayError::new(codes::UNCONFIGURED, format!("no driver {}", p.driver)))?;
        if !d.caps().supports(op) {
            return Err(PayError::new(
                codes::UNSUPPORTED,
                format!("{} cannot {op:?}", p.driver),
            ));
        }
        Ok(d)
    }

    /// Pick a provider for a new payment (authorize).
    pub fn route(
        &self,
        category: &str,
        amount: Money,
        currency: Currency,
    ) -> Result<&Provider, PayError> {
        self.route_op(category, Op::Authorize, amount, currency)
    }

    /// First provider in the category's lane that is enabled, lists the category, and
    /// whose driver supports `op` and `currency`; else `pay.no_route`.
    pub fn route_op(
        &self,
        category: &str,
        op: Op,
        amount: Money,
        currency: Currency,
    ) -> Result<&Provider, PayError> {
        amount.positive()?;
        let lane = self
            .matrix
            .lanes
            .get(category)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        for id in lane {
            let Some(p) = self.providers.get(id) else {
                continue;
            };
            if !p.serves(category) {
                continue;
            }
            match self.driver_for(id, op) {
                Ok(d) if d.supports_currency(currency) => return Ok(p),
                _ => continue,
            }
        }
        let msg = format!("no provider for {category} {op:?} in {currency}");
        Err(PayError::new(codes::NO_ROUTE, msg))
    }
}
