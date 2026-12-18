//! `Conn`: the guarded handle passed to `Store::read` / `Store::write`, with typed helpers.

use rusqlite::{Connection, OptionalExtension, Params, Row};

use crate::{guard, Error, Result};

/// Map one result row into a value. Implemented for tuples of up to four columns.
pub trait FromRow: Sized {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self>;
}

macro_rules! tuple_from_row {
    ($($t:ident $i:tt),+) => {
        impl<$($t: rusqlite::types::FromSql),+> FromRow for ($($t,)+) {
            fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
                Ok(($(row.get::<_, $t>($i)?,)+))
            }
        }
    };
}
tuple_from_row!(A 0);
tuple_from_row!(A 0, B 1);
tuple_from_row!(A 0, B 1, C 2);
tuple_from_row!(A 0, B 1, C 2, D 3);

/// A guarded connection inside one transaction. Every statement passes [`guard::check`];
/// a read handle refuses writes. There is no batch or raw-connection escape hatch.
#[derive(Debug)]
pub struct Conn<'a> {
    pub(crate) inner: &'a Connection,
    writable: bool,
}

impl<'a> Conn<'a> {
    pub(crate) fn new(inner: &'a Connection, writable: bool) -> Self {
        Self { inner, writable }
    }

    /// Run one write statement; returns the number of rows changed.
    pub fn execute(&self, sql: &str, params: impl Params) -> Result<usize> {
        guard::check(sql)?;
        if !self.writable {
            return Err(Error::Refused("write inside Store::read".into()));
        }
        Ok(self.inner.execute(sql, params)?)
    }

    /// Exactly one row, or [`Error::NotFound`].
    pub fn one<T: FromRow>(&self, sql: &str, params: impl Params) -> Result<T> {
        self.opt(sql, params)?.ok_or(Error::NotFound)
    }

    /// Zero or one row.
    pub fn opt<T: FromRow>(&self, sql: &str, params: impl Params) -> Result<Option<T>> {
        let mut st = self.prepare(sql)?;
        Ok(st.query_row(params, |r| T::from_row(r)).optional()?)
    }

    /// Every row.
    pub fn all<T: FromRow>(&self, sql: &str, params: impl Params) -> Result<Vec<T>> {
        let mut st = self.prepare(sql)?;
        let rows = st.query_map(params, |r| T::from_row(r))?;
        Ok(rows.collect::<rusqlite::Result<Vec<T>>>()?)
    }

    /// Guard a query and refuse anything that is not read-only in a read handle.
    fn prepare(&self, sql: &str) -> Result<rusqlite::CachedStatement<'a>> {
        guard::check(sql)?;
        let st = self.inner.prepare_cached(sql)?;
        if !self.writable && !st.readonly() {
            return Err(Error::Refused("write inside Store::read".into()));
        }
        Ok(st)
    }
}
