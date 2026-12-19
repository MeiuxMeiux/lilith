#!/usr/bin/env bash
# HEARTH-11 the built Linux packages boot to the wizard: unpack target/dist's .deb
# (dpkg-deb -x) and .AppImage (--appimage-extract) into a mktemp dir, no root, no install,
# then run e2e/client/unit-smoke.sh against what is inside: the packaged lilithd, the
# packaged ui/ resources and (deb) the packaged user unit. The AppImage ships no unit
# (the tray starts lilithd), so its leg runs the repo unit over the AppImage's lilithd + ui.
# Usage: pkg-smoke.sh [deb|appimage|all]. SKIP (3) when a package or tool is missing.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
which=${1:-all}
ver=$(sed -n 's/^  "version": "\([^"]*\)",$/\1/p' "$root/apps/client/src-tauri/tauri.conf.json")
dist=$root/target/dist
tmp=$(mktemp -d "${TMPDIR:-/tmp}/lilith-pkg-smoke.XXXXXX")
fail() { echo "pkg-smoke: FAIL $*"; exit 1; }
need() { [ -e "$1" ] || fail "$2 has no $1"; }

deb() {
  local f=$dist/lilith-$ver-linux-x86_64.deb x=$tmp/deb
  [ -f "$f" ] || { echo "SKIP pkg-smoke deb: no $f (just dist linux)"; return 3; }
  command -v dpkg-deb >/dev/null || { echo "SKIP pkg-smoke deb: no dpkg-deb"; return 3; }
  sha256sum -c --status <(sed "s|  |  $dist/|" "$f.sha256") || fail "deb sha256 does not match $f.sha256"
  dpkg-deb -x "$f" "$x"
  need "$x/usr/bin/lilithd" deb; need "$x/usr/lib/systemd/user/lilithd.service" deb
  need "$x/usr/lib/Lilith/ui/admin/shell/dist/li-admin-shell.js" deb
  echo "deb: unpacked $(basename "$f") -> $x"
  LILITHD=$x/usr/bin/lilithd LILITH_LIB=$x/usr/lib/Lilith \
    "$root/e2e/client/unit-smoke.sh" "$x/usr/lib/systemd/user/lilithd.service"
}

appimage() {
  local f=$dist/lilith-$ver-linux-x86_64.AppImage x=$tmp/appimage
  [ -f "$f" ] || { echo "SKIP pkg-smoke appimage: no $f (just dist linux)"; return 3; }
  sha256sum -c --status <(sed "s|  |  $dist/|" "$f.sha256") || fail "AppImage sha256 does not match $f.sha256"
  mkdir -p "$x" && cp "$f" "$x/app" && chmod +x "$x/app"
  (cd "$x" && ./app --appimage-extract >/dev/null) || fail "AppImage did not extract"
  local r=$x/squashfs-root
  need "$r/usr/bin/lilithd" AppImage; need "$r/usr/lib/Lilith/ui/admin/shell/dist/li-admin-shell.js" AppImage
  echo "appimage: extracted $(basename "$f") -> $r"
  LILITHD=$r/usr/bin/lilithd LILITH_LIB=$r/usr/lib/Lilith "$root/e2e/client/unit-smoke.sh"
}

case "$which" in
  deb) deb;;
  appimage) appimage;;
  all) rc=0; deb || rc=$?; [ "$rc" = 0 ] || exit "$rc"; appimage;;
  *) echo "usage: pkg-smoke.sh [deb|appimage|all]"; exit 2;;
esac
echo "pkg-smoke $which: ok ($tmp)"
