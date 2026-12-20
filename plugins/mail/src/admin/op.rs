//! The admin operations, which ones mutate (CSRF) and the live RBAC permission each needs.

use crate::boxes::scope;
use crate::notify::Kind;

/// One admin operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    InboxList {
        before: Option<i64>,
    },
    InboxRead(i64),
    Outbox,
    Compose,
    /// Template catalog for compose: id, title, variable schema.
    Templates,
    /// Render a template with caller variables (HTML + text twin); never sends.
    Preview,
    BroadcastCreate,
    DryRun(i64),
    BroadcastSend(i64),
    Deliverability,
    /// Mailboxes (`/admin/boxes/*`, [`crate::boxes::api`]): addresses and their forwards.
    BoxAddresses,
    BoxAddressCreate,
    BoxAddressUpdate(i64),
    BoxForwardAdd(i64),
    /// Threads, newest first: optional address filter and id cursor.
    BoxThreads {
        address: Option<i64>,
        before: Option<i64>,
    },
    BoxThread(i64),
    BoxReply(i64),
    BoxCompose,
    /// My notification switches (`/api/notify/me*`, [`super::me`]): any signed-in user.
    NotifyMe,
    NotifyKind(Kind),
    NotifyDigest,
    /// Mail test mode (`/admin/test-mode`, [`super::test_mode`]): owner only, no agents.
    TestMode,
    TestModeSet,
}

impl Op {
    /// POST operations need a CSRF token (preview included: same rule as every write).
    pub fn mutating(self) -> bool {
        matches!(
            self,
            Op::Compose
                | Op::Preview
                | Op::BroadcastCreate
                | Op::BroadcastSend(_)
                | Op::BoxAddressCreate
                | Op::BoxAddressUpdate(_)
                | Op::BoxForwardAdd(_)
                | Op::BoxReply(_)
                | Op::BoxCompose
                | Op::NotifyKind(_)
                | Op::NotifyDigest
                | Op::TestModeSet
        )
    }

    /// Personal operations: a signed-in user acts on their own rows; no RBAC permission.
    pub fn personal(self) -> bool {
        matches!(self, Op::NotifyMe | Op::NotifyKind(_) | Op::NotifyDigest)
    }

    /// The RBAC permission checked live before the operation runs.
    pub fn perm(self) -> &'static str {
        match self {
            Op::InboxList { .. } | Op::InboxRead(_) | Op::Outbox | Op::Deliverability => {
                super::PERM_VIEW
            }
            Op::Compose | Op::Templates | Op::Preview => super::PERM_SEND,
            Op::BroadcastCreate | Op::DryRun(_) | Op::BroadcastSend(_) => super::PERM_BROADCAST,
            Op::BoxAddressCreate | Op::BoxAddressUpdate(_) | Op::BoxForwardAdd(_) => {
                scope::ADDRESSES
            }
            Op::BoxAddresses | Op::BoxThreads { .. } | Op::BoxThread(_) => scope::READ,
            Op::BoxReply(_) | Op::BoxCompose => scope::REPLY,
            Op::TestMode | Op::TestModeSet => super::test_mode::PERM,
            Op::NotifyMe | Op::NotifyKind(_) | Op::NotifyDigest => "",
        }
    }
}
