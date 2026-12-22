# Changelog

Hand-kept. One entry per release export, newest on top.

## 0.2.2
- Fixed: the 0.2.1 Linux files do not start on Ubuntu 24.04 or anything older than glibc 2.43.
  If you have such a system, skip 0.2.1. The Linux files are now built on Ubuntu 22.04, and the
  release build stops if a program inside them needs more than glibc 2.35.
- Booking: an optional shortest booking (`requests.min_hours`, off by default). The owner can
  override it, and that is a separate yes from booking over another request: the panel asks each
  question on its own, so a short booking on a taken day is never accepted without saying so.
- Booking and scheduled runs that share one vehicle can no longer overlap; the check runs inside
  the write.
- App sign-in: an app can sign in through the system browser with your passkey and a one-time
  code (`/admin/app-sign-in`). No released app uses it yet.
- The desktop app reads its update key from `apps/client/release-keys.pub`. The file holds no key
  yet, so updates stay off, as before.
- Upgrading from 0.2.1 keeps your data: tested on the 0.2.1 database layout.
- Known and not fixed: on Windows, Lilith does not start at sign-in, and killing the desktop app
  leaves its server running. The installers are still unsigned.

## 0.2.1
- The desktop client now builds from the public repo: the `meiux-shell` source ships in
  `vendor/meiux-shell` (MIT OR Apache-2.0), so `cargo build --locked` in `apps/client/src-tauri`
  works from a fresh clone.
- Contributor templates: bug and idea issue forms (blank issues off, links to Discussions and
  the private security form), a pull request template with a made-to-fail step, and a
  CONTRIBUTING guide that gets a new contributor to a tested change in about 15 minutes.

## 0.2.0
- Client portal: a members' home page at `/account`, filtered by role.
- Hearth: a tray that runs and watches the server on your own computer, a first-run wizard,
  backups to a local folder, update and roll back with the data kept.
- Unsigned installers for Linux (deb, AppImage), Windows (per-user) and macOS (Apple
  Silicon), built by a manual GitHub Actions workflow. Not yet: OS signing, automatic
  updates, the release key.

## 0.1.0
- First public export: the engine crates, the lilithd server, the admin, site and kit UI, the
  plugins, the generic skins and the product template.
