//! The thing a permission check is about (W3-04a): a node in a subtree, or global.

/// What is being acted on. `kind` + `id` name it; `ancestors` are the ids of every
/// enclosing node in the same `kind` tree (root first), supplied by the owning module.
/// [`Resource::global`] is "no particular resource": only global grants reach it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resource {
    pub kind: String,
    pub id: String,
    pub ancestors: Vec<String>,
}

impl Resource {
    /// The resource used by [`super::can`]: matched by global grants only.
    pub fn global() -> Self {
        Self::default()
    }

    /// A node `id` of tree `kind` under `ancestors` (root first).
    pub fn new(kind: &str, id: &str, ancestors: &[&str]) -> Self {
        let (kind, id) = (kind.into(), id.into());
        let ancestors = ancestors.iter().map(|a| a.to_string()).collect();
        Self {
            kind,
            id,
            ancestors,
        }
    }

    /// Whether a grant scoped to subtree root (`kind`, `root`) covers this resource.
    pub(super) fn under(&self, kind: &str, root: &str) -> bool {
        !self.kind.is_empty()
            && self.kind == kind
            && (self.id == root || self.ancestors.iter().any(|a| a == root))
    }
}
