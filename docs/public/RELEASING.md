# Releasing: the update key, signing and verifying

The desktop app's updater (Hermes, `crates/lilith-update`) installs only releases whose
manifest is signed by a key the app was built to trust. This page covers making that key,
where its public half goes, how to sign a release with the machine offline, how anyone
verifies a download, and how to rotate the key. Examples use the fictional product Nocturne.

**Who does this.** The publisher, on their own machine. The private half never goes on a
server, in a repo, in CI, in an env var or near an agent. Everything here uses `openssl`
3.x (`openssl version`) and standard shell tools. No paid service is needed.

## What gets signed (the format)

- Key: plain Ed25519. The app and server read the public half as **one line of base64
  holding the 32 raw key bytes** (`lilith_update::parse_key`).
- Manifest signature: `manifest.json.sig` = base64 of the 64-byte Ed25519 signature over
  the text `lilith-manifest-v1` + newline + the exact bytes of `manifest.json`
  (`lilith_update::SIG_PREFIX`). A signature over the manifest alone is refused.
- This is **not** minisign or the Tauri updater format. The build never sets
  `TAURI_SIGNING_*` (`scripts/client-build.sh`), and minisign signatures won't verify.

## 1. Make the key (once, offline)

Disconnect the network. Then:

```sh
umask 077
mkdir -p ~/release-key && cd ~/release-key
openssl genpkey -algorithm ed25519 -aes-256-cbc -out release.key.pem   # asks for a passphrase
openssl pkey -in release.key.pem -pubout -out release.pub.pem
openssl pkey -pubin -in release.pub.pem -outform DER | tail -c 32 | openssl base64 -A > release.pub.b64
cat release.pub.b64; echo        # 44 characters ending in "=": the public half
```

Keep `release.key.pem` and its passphrase in two separate places, such as an encrypted USB
stick and a password manager, plus an offline backup of both. Lose either and you rotate
(section 5). `release.pub.pem` and `release.pub.b64` are public.

## 2. Where the public half goes

Two places, both public material only:

| Where | File | Effect |
|---|---|---|
| The server | `<data>/downloads/release-keys.pub` (`<data>` = `data` in the server's `lilith.toml`) | One base64 key per line, `#` comments, at most 4 KiB. Publishing a release and serving a database release need it. With no file, or any bad line, the server has no keys and refuses to publish (`409 no_release_keys`). |
| The desktop app | `apps/client/release-keys.pub` (same format) | Read at build time and compiled in; no source edit. With no key line updates are off and the app says so. A bad line, or a private key, stops the build. |

Add the line, commit it, then build and ship that app. `just release-verify <dir>` checks a signed
release folder (manifest, signature, installers) against that file.

Copy the public half over by any route you like (`scp`, paste). Never copy the `.pem`
private key.

## 3. Sign a release (offline)

On the build machine, for each installer, note the size and sha256:

```sh
wc -c < Nocturne_0.2.0_amd64.deb
sha256sum Nocturne_0.2.0_amd64.deb        # macOS: shasum -a 256
```

Write `manifest.json`. Unknown fields are refused, `version` starts with `v`, times are
unix seconds, `expires - released` is at most 30 days, `released` can't be in the future,
every `url` is `https://`, and `os`/`arch` are Rust's names (`linux`, `windows`, `macos`;
`x86_64`, `aarch64`):

```json
{
  "channel": "stable",
  "version": "v0.2.0",
  "released": 1767225600,
  "expires": 1769817600,
  "rollout": 100,
  "notes": "Nocturne 0.2.0",
  "assets": [
    {"os": "linux", "arch": "x86_64",
     "url": "https://nocturne.example/files/Nocturne_0.2.0_amd64.deb",
     "sha256": "<64 hex>", "size": 5600000}
  ]
}
```

`date +%s` gives "now". Optional fields: `min_from` (the oldest version that may update in
place) and `rollout` (0 to 100, default 100). Carry `manifest.json` to the offline
machine (USB), then sign:

```sh
cd ~/release-key
printf 'lilith-manifest-v1\n' > msg.bin
cat /path/to/manifest.json >> msg.bin
openssl pkeyutl -sign -inkey release.key.pem -rawin -in msg.bin -out sig.bin
openssl base64 -A -in sig.bin -out manifest.json.sig
openssl pkeyutl -verify -pubin -inkey release.pub.pem -rawin -in msg.bin -sigfile sig.bin
rm msg.bin sig.bin
```

The verify line must print `Signature Verified Successfully`. Never edit `manifest.json`
after signing. Even a reformat breaks the signature.

**Per-file signatures for the download page.** For each installer `F`, sign the bytes and
write a checksum line:

```sh
openssl pkeyutl -sign -inkey release.key.pem -rawin -in "$F" -out "$F.sig.bin"
openssl base64 -A -in "$F.sig.bin" -out "$F.sig" && rm "$F.sig.bin"
sha256sum "$F" >> SHA256SUMS
```

Never sign a file whose first line is `lilith-manifest-v1`. Only manifests carry that
prefix.

## 4. Publish

Put `manifest.json` and `manifest.json.sig` in `<data>/downloads/<channel>/` on the
server (`stable` or `beta`), or publish them through the admin API
`POST /admin/api/downloads/releases/<channel>`, body `{"manifest": "...", "sig": "..."}`.
That route needs a signed-in admin with `settings.edit`, a fresh step-up and the CSRF header.
Agent tokens are refused. The server checks the signature against `release-keys.pub` before storing
anything (`422 signature` on a mismatch). Rollback (`.../rollback`) appends a revision
pointing at an earlier one and never rewrites. Downloads stay 404 until an admin turns the rollout
switch on (`PUT /admin/api/downloads` `{"rollout": true}`, off by default).

## Verify a download (anyone)

```sh
sha256sum -c SHA256SUMS --ignore-missing
openssl base64 -d -A -in Nocturne_0.2.0_amd64.deb.sig -out sig.bin
openssl pkeyutl -verify -pubin -inkey release.pub.pem -rawin \
  -in Nocturne_0.2.0_amd64.deb -sigfile sig.bin
```

`release.pub.pem` is published next to the downloads. To build it from the base64 line,
add the fixed Ed25519 header:

```sh
{ printf '\x30\x2a\x30\x05\x06\x03\x2b\x65\x70\x03\x21\x00'; openssl base64 -d -A -in release.pub.b64; } \
  | openssl pkey -pubin -inform DER -out release.pub.pem
```

## 5. Rotate the key

Both lists hold several keys, and a release verifies if any listed key signed it.

1. Make a new key (section 1) under a new folder name.
2. Add the new public line **next to** the old one in `release-keys.pub` and in
   `apps/client/release-keys.pub`. Ship that app version signed with the **old** key.
3. Once installs have that version (watch your download numbers; manifests expire within
   30 days anyway), sign releases with the new key.
4. Remove the old line from `release-keys.pub` and, in a later app version, from
   `apps/client/release-keys.pub`. Keep the old private key offline until no supported install trusts it,
   then destroy it.

**If the private key leaks:** remove its line from `release-keys.pub` at once, so the server
refuses its manifests. Ship a new app version without it, signed with a key the installed
apps still trust. If none is left, users must reinstall by hand, so set `min_from` to make
that explicit.

## Rehearse first

Run sections 1 to 3 once with a throwaway key in a temp folder. Then put its public half
in a test instance's `release-keys.pub` and publish there, before you make the real key.

## Build with GitHub Actions

`.github/workflows/release.yml` builds the installers on GitHub's runners. It runs only when
started by hand: it has no push, pull request or schedule trigger, and `scripts/check.sh`
fails if one is added. Run it on a public repository, where Linux, Windows and macOS runner
minutes are free; on a private one they count against your paid minutes.

1. Bump the version in `Cargo.toml` (`[workspace.package]`), `apps/client/src-tauri/Cargo.toml`
   and `apps/client/src-tauri/tauri.conf.json`, add a CHANGELOG entry, commit and push.
2. On GitHub: Actions, **release**, **Run workflow**, and type the version without the `v`
   (for example `0.2.0`). A version that does not match the tree is refused.
3. Three builds run side by side:

   | Runner | Files |
   |---|---|
   | ubuntu-22.04 | `lilith-<v>-linux-x86_64.deb` (also installs a systemd user unit, `lilithd.service`) and `lilith-<v>-linux-x86_64.AppImage` |
   | windows-latest | `lilith-<v>-windows-x86_64-setup.exe`, installed for the current user only; it checks for WebView2 and fetches Microsoft's small bootstrapper only if WebView2 is missing |
   | macos-latest | `lilith-<v>-macos-aarch64.dmg` (Apple Silicon) |

   Each installer holds the tray app with `lilithd` beside it, plus the admin UI, and has a
   `<file>.sha256` next to it. Known gap: on Linux and macOS the admin UI lands in the app's
   resource folder, where the tray does not look yet, so only the Windows tray opens the
   wizard from an installed copy.
   The Linux files are built on Ubuntu 22.04 on purpose, so they run on glibc 2.35 or newer.
   `scripts/glibc-floor.sh` checks every program inside them and stops the build if one needs
   more. A `just dist linux` on a newer system only warns: do not publish that build.
4. A last job checks every `.sha256` file and uploads all of them to a **draft** release
   `v<version>`. Nothing is public until you read the draft and press Publish.

What the workflow does not do: sign anything. No signing key exists on GitHub, and
`TAURI_SIGNING_*` is never set. Windows SmartScreen and macOS Gatekeeper warn about unsigned
installers, so say that on your download page. To let installs update themselves, sign a
manifest offline (sections 1 to 3) and ship an app that trusts your key.

The workflow builds the desktop app, so the repository must contain `vendor/meiux-shell`. If
it is missing, the build stops and says so.

**The same files, built locally:** `just dist linux` or `just dist windows` (Windows through
`cargo-xwin` and `makensis`) writes the same file names to `target/dist/`, keeping a dated
copy of every build. Both need `cargo install tauri-cli --version 2.12.6 --locked`. macOS
builds need a Mac, so only the workflow makes them.
