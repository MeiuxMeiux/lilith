//! OH-06: the one skin block for updates, so the block model stays small.
use serde::{Deserialize, Serialize};

use super::{PostList, PostPage};

/// An updates block as the host filled it: the list, or a post page's header / footer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "part", rename_all = "snake_case")]
pub enum PostBlock {
    List(PostList),
    Head(Box<PostPage>),
    Foot(Box<PostPage>),
}

impl PostBlock {
    pub fn html(&self) -> String {
        match self {
            Self::List(l) => l.html(),
            Self::Head(p) => p.header(),
            Self::Foot(p) => p.footer(),
        }
    }
}
