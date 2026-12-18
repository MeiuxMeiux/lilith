//! W5-04c contact email: the check, the freeze at checkout (given, else a member's
//! profile email from the host port [`MemberEmails`], read just before the checkout tx) and the reads. `commerce_order_emails` is a
//! side table, so orders placed before it have no row and read `None`.

use lilith_store::{Conn, Ulid};

use crate::cart::Owner;
use crate::error::Result;
use crate::model::Commerce;

/// Longest contact email kept (RFC 5321 path limit), in bytes.
pub(crate) const EMAIL_MAX: usize = 254;

/// A checkout contact email, trimmed, or `None` when it is not one: at most
/// [`EMAIL_MAX`] bytes, exactly one `@` with text on both sides, a dotted domain, and no
/// control, space or markup characters (so it can never smuggle HTML or headers).
pub(crate) fn clean_email(raw: &str) -> Option<String> {
    let e = raw.trim();
    let bad = |c: char| c.is_control() || c.is_whitespace() || "<>\"'(),;:[]\\`".contains(c);
    if e.len() > EMAIL_MAX || e.chars().any(bad) {
        return None;
    }
    let (local, domain) = e.split_once('@')?;
    let dotted = domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.');
    (!local.is_empty() && !domain.contains('@') && dotted).then(|| e.to_owned())
}

/// Host port for the one cross-owner read commerce needs (SECURITY-REVIEW-1 P9): a
/// member's profile email. The host reads its own tables; the plugin never does.
pub trait MemberEmails: Send + Sync {
    /// The member's profile email as stored, `None` without one.
    fn email(&self, member: &str) -> Option<String>;
}

/// Freeze the order's contact email once: `(email, source)` resolved before the tx
/// ([`Commerce::contact_for`]); none means no row. Insert-only.
pub(crate) fn contact_in(
    t: &Conn<'_>,
    order: Ulid,
    found: Option<&(String, &'static str)>,
    now: i64,
) -> lilith_store::Result<()> {
    if let Some((email, source)) = found {
        t.execute(
            "INSERT INTO commerce_order_emails (order_id, email, source, at_ms)
             VALUES (?1, ?2, ?3, ?4)",
            (order, email, source, now),
        )?;
    }
    Ok(())
}

/// The contact email frozen on `order` (`None` for orders without one, including every
/// order placed before W5-04c). For the receipt sender, inside its own transaction.
pub(crate) fn order_email_in(t: &Conn<'_>, order: Ulid) -> lilith_store::Result<Option<String>> {
    let q = "SELECT email FROM commerce_order_emails WHERE order_id = ?1";
    Ok(t.opt::<(String,)>(q, [order])?.map(|(e,)| e))
}

impl Commerce {
    /// The contact email frozen on `order` at checkout, if any.
    pub fn order_email(&self, order: Ulid) -> Result<Option<String>> {
        Ok(self.store.read(|t| order_email_in(t, order))?)
    }

    /// The member's clean profile email right now, through the host port (`None`
    /// without a port, an email, or when the stored one is not a clean address).
    pub fn profile_email(&self, member: &str) -> Result<Option<String>> {
        let port = self.members.as_ref();
        Ok(port
            .and_then(|p| p.email(member))
            .and_then(|e| clean_email(&e)))
    }

    /// The contact to freeze: the given (already cleaned) email, else a member's
    /// profile email; guests without one get none.
    pub(crate) fn contact_for(
        &self,
        given: Option<&str>,
        owner: &Owner,
    ) -> Result<Option<(String, &'static str)>> {
        Ok(match (given, owner) {
            (Some(e), _) => Some((e.to_owned(), "given")),
            (None, Owner::Member(id)) => self.profile_email(id)?.map(|e| (e, "profile")),
            (None, Owner::Guest(_)) => None,
        })
    }
}
