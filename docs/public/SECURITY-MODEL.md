# Security model

What protects what in a lilith instance, in one page. Each line is enforced by code or a
check in the tree, not by convention.

## Who can sign in

- **Passkeys only.** No passwords by default (a `passphrase` feature exists, off in the
  default build). The first owner registers through a one-time setup link printed at
  first boot, valid 30 minutes.
- **Sessions** are a `__Host-` cookie, HttpOnly, SameSite=Lax, rotated whenever privilege
  changes.
- **Step-up.** Keys, devices, backups and plugin installs ask for a fresh passkey check;
  it lasts 5 minutes.
- **App sign-in** happens in the system browser, never inside the app. The app sends a PKCE
  challenge and opens a page on your site; that page asks for a fresh passkey check and
  returns to the app's one fixed link with a code. The code works once, for 60 seconds, and
  only with the secret the app kept. The app gets a session and never sees a credential;
  removing the passkey that approved it ends that session. Approvals and redeems are audited.

## Who can do what

- **Roles:** owner, admin, editor, moderator, support, member. Each request checks the role
  live in the database; nothing is baked into a token, so a revoked role stops working on
  the next request.
- **Agent tokens** are minted by an admin with explicit scopes. No scope can read secrets,
  manage passkeys or raise a spending cap.

## Secrets

- **The vault** stores every key, encrypted per secret with XChaCha20-Poly1305 under a
  master key in `<data>/vault.master` (0600). It is write-only: the API returns a
  fingerprint and the last four characters, never the value.
- **Keys enter only through the admin panel** after a passkey sign-in. The config loader
  refuses secret-looking environment variables; no key belongs in a file, env var, log or
  commit.
- **Backups hold ciphertext only** (age, to the owner's public key) and never the master
  key. Master key export is owner-only and off by default; see [BACKUP.md](BACKUP.md).

## Data

- **No wipes.** No code path drops, truncates or replaces the database, logs or data
  directories. Migrations only add. A restore writes a new file; switching to it keeps
  the old one. A guard script in the build checks this.
- **Audit log** is hash-chained and append-only. `lilith audit verify --data <dir>` names
  the first bad row if anything was changed.
- **Plugins** own their own tables, add migrations only, do nothing while disabled, and
  disabling never deletes data.

## The web surface

- Strict Content-Security-Policy, no inline script or style, no third-party origins.
- CSRF tokens on state-changing requests, rate limits, bot checks on public forms.
- **Uploads** are typed by content (not by name), size-capped and re-encoded; SVG is refused.
- **Rich text** is a block model rendered on the server; raw user HTML is never served.

## Outbound calls

- Every outbound HTTP request goes through one egress layer: hosts allowlisted per
  capability, private-address (SSRF) guards, timeouts and size caps.
- Every paid call is written to a ledger, and paid capabilities start with a $0 cap.
- Storage reads go through the database manifest, never a bucket listing.

## Desktop and updates

- The desktop app (Tauri 2) grants capabilities per window, keeps CSP on, and installs
  only updates whose manifest is signed by the publisher's Ed25519 key
  ([RELEASING.md](RELEASING.md)). The signing key is held offline by the publisher.
- Licence leases are signed with Ed25519; clients embed the public key only.

## Supply chain

- Lockfiles committed, toolchain pinned, `cargo deny` and `cargo audit` in the CI gate,
  secret scanning over the tree and its history.

## Reporting a problem

Report a suspected vulnerability privately to the maintainers of the instance or of this
project; do not open a public issue with exploit details.
