//! Plain types: node kinds, statuses and the node row.

use std::fmt;
use std::str::FromStr;

use lilith_store::{FromRow, Row};

/// What a node is. Any kind may nest under any other; the UI decides what it offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Area,
    Page,
    Section,
    Post,
}

/// Lifecycle. There is no "deleted": archive keeps the row and its slug.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Draft,
    Scheduled,
    Published,
    Archived,
}

macro_rules! words {
    ($t:ident { $($v:ident = $w:literal),+ }) => {
        impl $t {
            pub fn as_str(self) -> &'static str {
                match self { $($t::$v => $w),+ }
            }
        }
        impl fmt::Display for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }
        impl FromStr for $t {
            type Err = String;
            fn from_str(s: &str) -> Result<Self, String> {
                match s { $($w => Ok($t::$v),)+ _ => Err(format!("unknown {}: {s}", stringify!($t))) }
            }
        }
    };
}

words!(Kind { Area = "area", Page = "page", Section = "section", Post = "post" });
words!(Status {
    Draft = "draft",
    Scheduled = "scheduled",
    Published = "published",
    Archived = "archived"
});

/// One node. `parent` is `None` at the root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub id: String,
    pub parent: Option<String>,
    pub kind: Kind,
    pub slug: String,
    pub title: String,
    pub position: i64,
    pub status: Status,
    pub publish_at: Option<i64>,
    pub published_at: Option<i64>,
}

/// Columns [`Node::from_row`] expects, in order.
pub(super) const COLS: &str =
    "id, parent_id, kind, slug, title, position, status, publish_at, published_at";

fn parse<T: FromStr<Err = String>>(row: &Row<'_>, i: usize) -> rusqlite::Result<T> {
    let s: String = row.get(i)?;
    s.parse().map_err(|e: String| {
        rusqlite::Error::FromSqlConversionFailure(i, rusqlite::types::Type::Text, e.into())
    })
}

impl FromRow for Node {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let parent: String = row.get(1)?;
        Ok(Node {
            id: row.get(0)?,
            parent: (!parent.is_empty()).then_some(parent),
            kind: parse(row, 2)?,
            slug: row.get(3)?,
            title: row.get(4)?,
            position: row.get(5)?,
            status: parse(row, 6)?,
            publish_at: row.get(7)?,
            published_at: row.get(8)?,
        })
    }
}
