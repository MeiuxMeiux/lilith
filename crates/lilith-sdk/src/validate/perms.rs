//! `[[permissions]]` shape checks (A2-10); the host's RBAC re-checks ownership.

use crate::Manifest;

/// Built-in roles a plugin may grant by default (`owner` already holds `*`).
pub const DEFAULT_ROLES: &[&str] = &["admin", "editor", "moderator", "support", "member"];

/// `[[permissions]]`: `<ns>.<name>[.<more>]` with `ns` = plugin id (`-` -> `_`), lowercase
/// `[a-z][a-z0-9_]*` segments, <= 64 bytes, unique; default roles from [`DEFAULT_ROLES`].
/// Core namespaces and foreign ids are refused by the host's RBAC at install.
pub(crate) fn permissions(m: &Manifest) -> Result<(), String> {
    let prefix = format!("{}.", m.id.replace('-', "_"));
    let seg = |g: &str| {
        let mut ch = g.chars();
        matches!(ch.next(), Some('a'..='z')) && ch.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_'))
    };
    for (i, p) in m.permissions.iter().enumerate() {
        let shaped = p.id.len() <= 64 && p.id.split('.').count() >= 2 && p.id.split('.').all(seg);
        if !shaped || !p.id.starts_with(&prefix) {
            return Err(format!("permission {:?} must be {prefix}<name>", p.id));
        }
        if m.permissions[..i].iter().any(|q| q.id == p.id) {
            return Err(format!("permission {:?} declared twice", p.id));
        }
        if let Some(r) = p
            .default_roles
            .iter()
            .find(|r| !DEFAULT_ROLES.contains(&r.as_str()))
        {
            return Err(format!(
                "default role {r:?} for {:?} is not a non-owner built-in",
                p.id
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{Error, Manifest};

    const BASE: &str = "id = \"nocturne-chat\"\nname = \"Chat\"\nversion = \"0.1.0\"\n\
                        api = \"1.0\"\nkind = \"feature\"\n";

    fn parse(perms: &str) -> Result<Manifest, Error> {
        Manifest::parse(&format!("{BASE}{perms}")).map(|(m, _)| m)
    }

    #[test]
    fn prefixed_perms_with_builtin_roles_parse() {
        let m = parse("[[permissions]]\nid = \"nocturne_chat.post\"\ndefault_roles = [\"admin\", \"member\"]\n[[permissions]]\nid = \"nocturne_chat.mod.ban\"\n").unwrap();
        assert_eq!(m.permissions.len(), 2);
        assert_eq!(m.permissions[0].default_roles, ["admin", "member"]);
        assert!(m.permissions[1].default_roles.is_empty());
        assert!(
            parse("").unwrap().permissions.is_empty(),
            "the table is optional"
        );
    }

    #[test]
    fn foreign_star_bad_roles_and_duplicates_are_refused() {
        for body in [
            "id = \"*\"",
            "id = \"mail.send\"",
            "id = \"users.manage\"",
            "id = \"nocturne-chat.post\"",
            "id = \"nocturne_chat\"",
            "id = \"nocturne_chatx.post\"",
            "id = \"nocturne_chat.Post\"",
            "id = \"nocturne_chat.post\"\ndefault_roles = [\"owner\"]",
            "id = \"nocturne_chat.post\"\ndefault_roles = [\"nocturne_custom\"]",
            "id = \"nocturne_chat.post\"\nscope = \"x\"",
        ] {
            let got = parse(&format!("[[permissions]]\n{body}\n"));
            assert!(got.is_err(), "{body}: {got:?}");
        }
        let twice = "[[permissions]]\nid = \"nocturne_chat.post\"\n".repeat(2);
        assert!(matches!(parse(&twice), Err(Error::Invalid { .. })));
    }

    #[test]
    fn shipped_mail_and_community_manifests_declare_their_perms() {
        let mail = include_str!("../../../../plugins/mail/plugin.toml");
        let (m, _) = Manifest::parse(mail).unwrap();
        assert!(m
            .permissions
            .iter()
            .any(|p| p.id == "mail.send" && p.default_roles == ["admin"]));
        let community = include_str!("../../../../plugins/community/plugin.toml");
        let (c, _) = Manifest::parse(community).unwrap();
        assert!(c.permissions.iter().any(|p| p.id == "community.moderate"));
    }
}
