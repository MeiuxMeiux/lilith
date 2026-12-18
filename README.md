# Lilith

Lilith is a launch pad. One command turns an idea into a complete product monorepo: a public
site, mail, a passkey-first admin panel with skins and plugins, and an optional Tauri 2 desktop
app. It is written in Rust, runs on your own machine, and is built for agents first, with humans
as equals. Default installs make no outbound call, and anything paid starts at a $0 cap.
This is the 0.1.0 beta.

## The five faces
| Face | Lives in | Served at |
|---|---|---|
| Splash / site | `crates/lilith-skin`, `apps/lilithd/src/site`, `ui/site-islands` | `/` |
| Client portal | portal islands in `ui/site-islands`, `crates/lilith-skin` | `/account`, `/p/<plugin>` |
| Admin portal | `ui/admin/*`, `apps/lilithd/src/admin*` | `/admin` |
| Installers | `apps/client`, `crates/lilith-update`, `plugins/releases` | `/downloads` |
| Design kit | `ui/kit` (`li-*` components, tokens), `skins/` | all of the above |

## Quick start (Linux)
```
git clone <this repo> lilith && cd lilith
cargo build -p lilith-cli
cd .. && lilith/target/debug/lilith new nocturne --profile site --domain nocturne.example
cd nocturne && cargo build -p nocturne-server
./target/debug/nocturne-server seed
./target/debug/nocturne-server --dev --listen 127.0.0.1:8787
```
The server prints a one-time `http://localhost:8787/admin/setup#...` link: open it, register a
passkey, and you are the owner. In 0.1.0 a generated product depends on this checkout by path,
so keep both folders side by side.

## In 0.1.0
- In: `lilith new` with six profiles (cli, daemon, server, site, desktop, full), the site, mail
  with double opt-in, 13 skins, 30 plugins (16 in the default build), migrations that only add,
  restores that write a new file, a hash-chained audit log, and the signed-update mechanism.
- Cut or later: Windows and macOS installers (Linux AppImage and deb today, unsigned, updates
  switched off until the publisher adds a key), signup funnels on by default, a client portal
  home, a clients registry. SVG uploads are refused, not sanitized.
- Known limit: the desktop client (`apps/client`) builds on the `meiux-shell` crate. Only its pin
  (`vendor/meiux-shell.lock`, commit and manifest hash) ships here, not the crate itself, so this
  repository cannot build the client yet. The workspace (`cargo build --workspace`) does not include it and builds as is.

## License
MIT, see [LICENSE](LICENSE). Code that `lilith new` generates is yours: it carries no license
header and you may license it however you like. The name "Lilith", the mark and all art are not
covered by the code license.

See [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md) and [AGENTS.md](AGENTS.md).
