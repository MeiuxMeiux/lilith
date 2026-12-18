# supply chain guards: gitleaks, deny, audit (imported by the root justfile; uses its cargo/jobs vars)
# secret scan of the working tree and the full git history
scan:
    gitleaks dir . --config .gitleaks.toml --redact --no-banner
    gitleaks git . --config .gitleaks.toml --redact --no-banner

# dependency policy: licenses, bans, sources (deny.toml, owned by Q0-06)
deny:
    {{cargo}} deny check

# known-vulnerability scan of Cargo.lock
audit:
    {{cargo}} audit
