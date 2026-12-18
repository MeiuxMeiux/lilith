//! Member profile: display name, plain-text bio, avatar key reference; attribution.

use lilith_store::{Conn, Store, Ulid};

use super::{clean_line, in_tx, AuditHook, Error, Event, Members, Result, DELETED_NAME};
use crate::rbac;

/// A member's public profile. Holds no email and no key material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub user: Ulid,
    pub handle: Option<String>,
    pub display_name: String,
    pub bio: Option<String>,
    pub avatar_key: Option<String>,
    pub status: String,
}

/// A full replacement of the editable fields. Empty `bio` clears it.
#[derive(Debug, Clone, Default)]
pub struct ProfileEdit {
    pub display_name: String,
    pub bio: String,
    pub avatar_key: Option<String>,
}

/// Plain text up to 500 characters; newlines and tabs allowed, other controls refused.
/// Stored as typed and always rendered escaped (never HTML).
fn clean_bio(b: &str) -> Result<Option<String>> {
    let b = b.trim();
    let bad = b.chars().any(|c| c.is_control() && c != '\n' && c != '\t');
    if bad || b.chars().count() > 500 {
        return Err(Error::BadBio);
    }
    Ok((!b.is_empty()).then(|| b.to_owned()))
}

/// A storage key reference (`avatars/01h.../a.webp`), never a URL or a path escape.
fn clean_avatar(k: &str) -> Result<String> {
    let ok = (1..=200).contains(&k.len())
        && k.chars()
            .all(|c| matches!(c, 'a'..='z' | 'A'..='Z' | '0'..='9' | '/' | '_' | '.' | '-'))
        && !k.starts_with('/')
        && !k.split('/').any(|s| s.is_empty() || s == "." || s == "..");
    ok.then(|| k.to_owned()).ok_or(Error::BadAvatar)
}

/// The name content shows for `user`: [`DELETED_NAME`] once a member is deleted
/// (before and after the scrub) or the user is unknown.
pub fn attribution(c: &Conn<'_>, user: Ulid) -> Result<String> {
    let row: Option<(String, Option<String>)> = c.opt(
        "SELECT u.display_name, p.status FROM users u
         LEFT JOIN member_profiles p ON p.user_id = u.id WHERE u.id = ?1",
        [user],
    )?;
    Ok(match row {
        Some((name, None)) => name,
        Some((name, Some(s))) if s == "active" || s == "pending" => name,
        _ => DELETED_NAME.into(),
    })
}

/// Refuse unless `actor` is the live member themself or holds `users.manage` now.
pub(super) fn may_edit(c: &Conn<'_>, actor: Ulid, user: Ulid) -> Result<()> {
    if actor == user {
        rbac::role_of(c, actor)?;
        Ok(())
    } else {
        Ok(rbac::authorize(c, actor, "users.manage")?)
    }
}

impl Members {
    /// The profile of member `user` (any status; scrubbed fields read as `None`).
    pub fn profile(&self, store: &Store, user: Ulid) -> Result<Profile> {
        type Row = (Option<String>, Option<String>, Option<String>, String);
        let (row, name): (Option<Row>, Option<(String,)>) = store.read(|c| {
            let row = c.opt(
                "SELECT handle, bio, avatar_key, status FROM member_profiles WHERE user_id = ?1",
                [user],
            )?;
            Ok((
                row,
                c.opt("SELECT display_name FROM users WHERE id = ?1", [user])?,
            ))
        })?;
        let ((handle, bio, avatar_key, status), (display_name,)) =
            row.zip(name).ok_or(Error::Unknown)?;
        Ok(Profile {
            user,
            handle,
            display_name,
            bio,
            avatar_key,
            status,
        })
    }

    /// Replace the editable profile fields of active member `user`. Audited (no content).
    pub fn edit_profile(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        actor: Ulid,
        user: Ulid,
        edit: &ProfileEdit,
    ) -> Result<()> {
        let name = clean_line(&edit.display_name, 64).ok_or(Error::BadName)?;
        let bio = clean_bio(&edit.bio)?;
        let avatar = edit.avatar_key.as_deref().map(clean_avatar).transpose()?;
        in_tx(store, |c| {
            may_edit(c, actor, user)?;
            let n = c.execute(
                "UPDATE member_profiles SET bio = ?2, avatar_key = ?3
                 WHERE user_id = ?1 AND status = 'active'",
                (user, &bio, &avatar),
            )?;
            if n != 1 {
                return Err(Error::Unknown);
            }
            c.execute(
                "UPDATE users SET display_name = ?2,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1",
                (user, name),
            )?;
            Ok(hook.record(c, &Event::ProfileEdited { actor, user })?)
        })
    }
}
