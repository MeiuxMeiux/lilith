# Changelog

Hand-kept. One entry per release export, newest on top.

## 0.2.1 (unreleased)
- The desktop client now builds from the public repo: the `meiux-shell` source ships in
  `vendor/meiux-shell` (MIT OR Apache-2.0), so `cargo build --locked` in `apps/client/src-tauri`
  works from a fresh clone.
- Contributor templates: bug and idea issue forms (blank issues off, links to Discussions and
  the private security form), a pull request template with a made-to-fail step, and a
  CONTRIBUTING guide that gets a new contributor to a tested change in about 15 minutes.

## 0.2.0 (unreleased)
- Client portal: a members' home page at `/account`, filtered by role.
- Hearth: a tray that runs and watches the server on your own computer, a first-run wizard,
  backups to a local folder, update and roll back with the data kept.
- Unsigned installers for Linux (deb, AppImage), Windows (per-user) and macOS (Apple
  Silicon), built by a manual GitHub Actions workflow. Not yet: OS signing, automatic
  updates, the release key.

## 0.1.0 (unreleased)
- First public export: the engine crates, the lilithd server, the admin, site and kit UI, the
  plugins, the generic skins and the product template.
