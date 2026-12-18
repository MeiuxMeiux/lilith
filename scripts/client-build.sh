#!/usr/bin/env bash
# BETA-APP-03L: build the desktop client's Linux bundles locally (AppImage + deb) and write
# build.json (target, file, size, sha256, duration). Unsigned: no signing key is generated,
# read or referenced; updates stay off (RELEASE_KEYS empty in hermes.rs).
# Offline only: the bundler runs in a network-less namespace (unshare -Un --map-current-user;
# not -r: as namespace root the gtk plugin's cp -a fails preserving root ownership), so a missing
# tool (tauri-cli, linuxdeploy, appimagetool) fails with SKIP instead of a download.
# Output: target/client-build/linux/ (latest) + a stamped copy; never deletes old builds.
# Sizes are checked against the client-* rows in docs/BUDGETS.md (measure skip there, since
# `just budgets` in ci never builds the client; this script is their gate).
# Usage: scripts/client-build.sh linux [--min-free-gb N]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
cd "$root"

target=${1:-}
min_gb=10
[ "${2:-}" = --min-free-gb ] && min_gb=${3:?--min-free-gb needs a number}
case "$target" in
  linux) ;;
  windows) echo "SKIP client-build windows: waits on the keeper's J5 pick (BETA-APP-03)"; exit 0;;
  *) echo "usage: scripts/client-build.sh linux"; exit 2;;
esac

# Disk first: a release build + linuxdeploy staging needs room.
free_gb=$(df -Pk "$root" | awk 'NR==2 { print int($4 / 1048576) }')
if [ "$free_gb" -lt "$min_gb" ]; then
  echo "REFUSE client-build: ${free_gb}G free under $root, need ${min_gb}G (free space first)"
  exit 1
fi

# Tools: tauri-cli from PATH or the local tool root (cargo install --offline --root target/tools).
tauri=$(command -v cargo-tauri || true)
[ -z "$tauri" ] && [ -x target/tools/bin/cargo-tauri ] && tauri=$root/target/tools/bin/cargo-tauri
if [ -z "$tauri" ]; then
  echo "SKIP client-build linux: no cargo-tauri (offline: cargo install tauri-cli --version 2.12.6 --locked --offline --root target/tools)"
  exit 3
fi
cache=${XDG_CACHE_HOME:-$HOME/.cache}/tauri
for t in linuxdeploy-plugin-appimage.AppImage AppRun-x86_64; do
  [ -f "$cache/$t" ] || { echo "SKIP client-build linux: no $cache/$t (bundler would download it; ask the keeper)"; exit 3; }
done
ls "$cache"/linuxdeploy-*-x86_64.AppImage >/dev/null 2>&1 \
  || { echo "SKIP client-build linux: no linuxdeploy AppImage in $cache (ask the keeper)"; exit 3; }
# appimagetool downloads the type2 runtime unless handed one (LDAI_RUNTIME_FILE).
[ -f "$cache/runtime-x86_64" ] || { echo "SKIP client-build linux: no $cache/runtime-x86_64 (https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64; ask the keeper)"; exit 3; }
command -v dpkg-deb >/dev/null || { echo "SKIP client-build linux: no dpkg-deb"; exit 3; }

budget() { # budget <row name> -> bytes from docs/BUDGETS.md column 5
  awk -F'|' -v n="$1" '{ gsub(/ /, "", $2); gsub(/ /, "", $5) } $2 == n { print $5 }' docs/BUDGETS.md
}

stamp=$(date -u +%Y%m%dT%H%M%SZ)
out=$root/target/client-build/linux
keep=$root/target/client-build/$stamp-linux
mkdir -p "$out" "$keep"
log=$keep/build.log

echo "client-build linux: tauri build --bundles appimage,deb (offline, log $log)"
start=$(date +%s)
set +e
(
  cd apps/client/src-tauri
  # No updater artifacts, no signing: TAURI_SIGNING_* are never set here.
  LDAI_RUNTIME_FILE=$cache/runtime-x86_64 CARGO_INCREMENTAL=0 APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=1 CARGO_NET_OFFLINE=true \
    nb nice -n 10 unshare -Un --map-current-user "$tauri" build --bundles appimage,deb --ci -- --locked -j4
) >"$log" 2>&1
rc=$?
set -e
dur=$(( $(date +%s) - start ))
if [ "$rc" -ne 0 ]; then
  if grep -qiE 'download|resolve host|network|dns' "$log"; then
    echo "SKIP client-build linux: the bundler wanted the network (see $log); ask the keeper"
    exit 3
  fi
  echo "FAIL client-build linux: tauri build exit $rc after ${dur}s"; tail -20 "$log"; exit 1
fi

bundle=apps/client/src-tauri/target/release/bundle
newest() { local f n=""; for f in "$@"; do [ -f "$f" ] && { [ -z "$n" ] || [ "$f" -nt "$n" ]; } && n=$f; done; echo "$n"; }
appimage=$(newest "$bundle"/appimage/*.AppImage)
deb=$(newest "$bundle"/deb/*.deb)
[ -n "$appimage" ] && [ -n "$deb" ] \
  || { echo "FAIL client-build linux: missing bundle (appimage='$appimage' deb='$deb')"; exit 1; }

fail=0; entries=""
for pair in "client-appimage:$appimage:lilith.AppImage" "client-deb:$deb:lilith.deb"; do
  IFS=: read -r name src dst <<<"$pair"
  cp -f "$src" "$keep/$dst"
  cp -f "$src" "$out/$dst"
  size=$(wc -c <"$out/$dst" | tr -d ' ')
  sum=$(sha256sum "$out/$dst" | cut -d' ' -f1)
  b=$(budget "$name")
  if [ -n "$b" ] && [ "$size" -gt "$b" ]; then
    echo "FAIL $name $size > $b (+$((size - b)))"; fail=1
  else
    echo "ok   $name $size B${b:+ <= $b} sha256 $sum"
  fi
  entries+="${entries:+,}
    {\"name\": \"$name\", \"file\": \"$dst\", \"source\": \"$(basename "$src")\", \"size\": $size, \"sha256\": \"$sum\"}"
done

cat >"$out/build.json" <<JSON
{
  "target": "linux-x86_64",
  "stamp": "$stamp",
  "duration_s": $dur,
  "signed": false,
  "updates": "off",
  "artifacts": [$entries
  ]
}
JSON
cp -f "$out/build.json" "$keep/build.json"
echo "client-build linux: $out (and $keep), ${dur}s"
exit "$fail"
