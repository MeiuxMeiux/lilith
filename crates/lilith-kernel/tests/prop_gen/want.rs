//! The typed refusals each hostile twist may earn.
use lilith_kernel::packs::Reject;

/// What a hostile archive is allowed to end as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    Traversal,
    Symlink,
    Duplicate,
    TooLarge,
    Ratio,
    TooMany,
    /// Refused by the content scan: script, handler, script URL, unsafe or external ref.
    Markup,
    /// Unreadable: truncated, random, lying end record.
    Zip,
    /// Inert data; installs as plain files and nothing is extracted from it.
    Ok,
}

impl Want {
    pub fn allows(self, r: &Result<(), Reject>) -> bool {
        use Reject as R;
        match (self, r) {
            (Want::Ok, Ok(())) => true,
            (Want::Ok, Err(R::UnknownType(_))) => true,
            (_, Ok(())) => false,
            (Want::Traversal, Err(R::Traversal(_) | R::Zip(_))) => true,
            (Want::Symlink, Err(R::Symlink(_))) => true,
            (Want::Duplicate, Err(R::Duplicate(_))) => true,
            (Want::TooLarge, Err(R::FileTooLarge(_))) => true,
            (Want::Ratio, Err(R::Ratio(_) | R::FileTooLarge(_) | R::Zip(_))) => true,
            (Want::TooMany, Err(R::TooManyFiles)) => true,
            (Want::Zip, Err(R::Zip(_) | R::Manifest(_))) => true,
            (
                Want::Markup,
                Err(R::Script { .. } | R::EventHandler(_) | R::ScriptUrl(_) | R::Svg { .. }),
            ) => true,
            _ => false,
        }
    }
}
