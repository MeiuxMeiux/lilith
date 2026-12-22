#!/usr/bin/env bash
# REL2-A (L-01/L-02): build the Lilith installers with lilithd bundled beside the tray app.
# Usage: scripts/dist.sh linux|windows|macos [--ci] [--version X.Y.Z]
#   linux   -> lilith-<v>-linux-x86_64.deb (+ systemd user unit) and .AppImage
#   windows -> lilith-<v>-windows-x86_64-setup.exe (NSIS per-user; locally via cargo-xwin)
#   macos   -> lilith-<v>-macos-aarch64.dmg (CI only: needs a Mac)
# Each file gets <file>.sha256 (sha256sum format) in target/dist/. Unsigned: no signing key
# is generated, read or referenced; TAURI_SIGNING_* is never set; updates stay off.
# --ci: the GitHub Actions release.yml run (no disk floor, no nb, network allowed).
# Locally: refuses under 60G free on /mnt/c (when present) or 10G under the repo, and takes
# the nb build slot itself (never wrap this script in nb). Never deletes old builds.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
target=${1:-}; shift || true
ci=0; want=""
while [ $# -gt 0 ]; do
  case "$1" in
    --ci) ci=1;;
    --version) want=${2:?--version needs X.Y.Z}; shift;;
    *) echo "dist: unknown argument $1"; exit 2;;
  esac
  shift
done
case "$target" in linux|windows|macos) ;; *) echo "usage: scripts/dist.sh linux|windows|macos [--ci] [--version X.Y.Z]"; exit 2;; esac

conf=apps/client/src-tauri/tauri.conf.json
ver=$(sed -n 's/^  "version": "\([^"]*\)",$/\1/p' "$conf")
[[ $ver =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || { echo "dist: bad version '$ver' in $conf"; exit 2; }
grep -q "^version = \"$ver\"$" Cargo.toml || { echo "dist: Cargo.toml workspace version is not $ver"; exit 2; }
if [ -n "$want" ] && [ "$want" != "$ver" ]; then
  echo "dist: asked for $want but the tree says $ver (bump first: CHANGELOG, Cargo.toml, $conf)"; exit 2
fi

run=()
if [ "$ci" = 0 ]; then
  [ "$target" = macos ] && { echo "SKIP dist macos: needs a Mac (release.yml builds it on macos-latest)"; exit 3; }
  if [ -d /mnt/c ]; then
    c_gb=$(df -Pk /mnt/c | awk 'NR==2 { print int($4 / 1048576) }')
    [ "$c_gb" -ge 60 ] || { echo "REFUSE dist: C: has ${c_gb}G free, need 60G"; exit 1; }
  fi
  r_gb=$(df -Pk "$root" | awk 'NR==2 { print int($4 / 1048576) }')
  [ "$r_gb" -ge 10 ] || { echo "REFUSE dist: ${r_gb}G free under the repo, need 10G"; exit 1; }
  nb=$(command -v nb || true)
  run=(nice -n 10); [ -n "$nb" ] && run=(nice -n 10 "$nb")
  export CARGO_INCREMENTAL=0
fi
tauri=(cargo tauri)
command -v cargo-tauri >/dev/null || { echo "SKIP dist: no cargo-tauri (cargo install tauri-cli --version 2.12.6 --locked)"; exit 3; }
[ -f vendor/meiux-shell/Cargo.toml ] || {
  echo "FAIL dist: vendor/meiux-shell is missing (the desktop app builds on it; docs/OSS-RELEASE.md section 1b)"; exit 1; }

# 1. the admin UI and kit that lilithd serves (bundled as resources beside the app)
for d in ui/kit ui/admin/shell; do
  (cd "$d" && pnpm install --frozen-lockfile --ignore-scripts --silent && pnpm run build)
done

# 2. lilithd for the target, staged where tauri's externalBin wants it: bin/lilithd-<triple>
xwin=0
case "$target" in
  linux) triple=x86_64-unknown-linux-gnu; bundles=deb,appimage; exe="";;
  windows) triple=x86_64-pc-windows-msvc; bundles=nsis; exe=.exe
    case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) ;; *) xwin=1;; esac;;
  macos) triple=aarch64-apple-darwin; bundles=dmg; exe="";;
esac
if [ "$xwin" = 1 ]; then
  command -v cargo-xwin >/dev/null && command -v makensis >/dev/null \
    || { echo "SKIP dist windows: needs cargo-xwin and makensis"; exit 3; }
  ${run[@]+"${run[@]}"} cargo xwin build --release --locked -j4 -p lilithd --target "$triple"
else
  ${run[@]+"${run[@]}"} cargo build --release --locked -j4 -p lilithd --target "$triple"
fi
# G7: a release file must run on the oldest supported glibc. In CI too new = stop; a local build
# on a newer system only warns (fine for tests on this machine, never to publish).
floor() {
  [ "$target" = linux ] || return 0
  scripts/glibc-floor.sh "$@" && return 0
  [ "$ci" = 0 ] || { echo "FAIL dist: built on too new a system (docs/public/RELEASING.md)"; exit 1; }
  echo "WARN dist: do not publish this local build, older systems cannot start it"
}
floor "target/$triple/release/lilithd$exe"
mkdir -p apps/client/src-tauri/bin
cp -f "target/$triple/release/lilithd$exe" "apps/client/src-tauri/bin/lilithd-$triple$exe"

# 3. the tray app + installer, with the release overlay (sidecar, resources, user unit)
args=(build --ci --config tauri.release.conf.json --bundles "$bundles" --target "$triple")
[ "$xwin" = 1 ] && args+=(--runner cargo-xwin)
cache=${XDG_CACHE_HOME:-$HOME/.cache}/tauri
[ "$ci" = 0 ] && [ -f "$cache/runtime-x86_64" ] && export LDAI_RUNTIME_FILE=$cache/runtime-x86_64
(cd apps/client/src-tauri && APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=1 ${run[@]+"${run[@]}"} "${tauri[@]}" "${args[@]}" -- --locked -j4)

# 4. stable names + sha256 files in target/dist (a stamped copy keeps every earlier build)
bundle=apps/client/src-tauri/target/$triple/release/bundle
out=target/dist; keep=target/dist/$(date -u +%Y%m%dT%H%M%SZ)-$target
mkdir -p "$out" "$keep"
sum() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi; }
pick() { # pick <glob dir> <ext> <dest name>
  local f n=""
  for f in "$1"/*."$2"; do [ -f "$f" ] && { [ -z "$n" ] || [ "$f" -nt "$n" ]; } && n=$f; done
  [ -n "$n" ] || { echo "FAIL dist: no .$2 in $1"; exit 1; }
  cp -f "$n" "$out/$3"
  (cd "$out" && sum "$3" > "$3.sha256")
  cp -f "$out/$3" "$out/$3.sha256" "$keep/"
  echo "ok   $3 $(wc -c < "$out/$3" | tr -d ' ') B sha256 $(cut -d' ' -f1 < "$out/$3.sha256")"
}
base=lilith-$ver
case "$target" in
  linux) pick "$bundle/deb" deb "$base-linux-x86_64.deb"
         pick "$bundle/appimage" AppImage "$base-linux-x86_64.AppImage"
         floor "$out/$base-linux-x86_64.deb" "$out/$base-linux-x86_64.AppImage";;
  windows) pick "$bundle/nsis" exe "$base-windows-x86_64-setup.exe";;
  macos) pick "$bundle/dmg" dmg "$base-macos-aarch64.dmg";;
esac
echo "dist $target: $out (copy in $keep)"
