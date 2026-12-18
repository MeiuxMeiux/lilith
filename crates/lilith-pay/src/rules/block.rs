//! Blocklist by buyer id or email hash. Both lists yield the same blocker, so the
//! buyer is never told which one matched.
use super::Buyer;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Blocklist {
    pub buyer_ids: Vec<String>,
    pub email_hashes: Vec<String>,
}

impl Blocklist {
    pub(super) fn matches(&self, buyer: &Buyer) -> bool {
        let by_id = buyer
            .id
            .as_ref()
            .is_some_and(|id| self.buyer_ids.contains(id));
        let by_mail = buyer
            .email_hash
            .as_ref()
            .is_some_and(|h| self.email_hashes.iter().any(|x| x.eq_ignore_ascii_case(h)));
        by_id || by_mail
    }
}
