#!/usr/bin/env bash
# LILITH-R3-07: check a signed release folder the way the app does, with public material only: manifest.json.sig
# must be by a key in the key file, and each installer the manifest names must be in the folder with the
# same size and sha256. Usage: release-verify.sh <dir> [release-keys.pub]. Exit 0 ok, 1 refused, 2 usage.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
[ $# -ge 1 ] || { echo "usage: release-verify.sh <dir> [release-keys.pub]"; exit 2; }
dir=$1 keys=${2:-$root/apps/client/release-keys.pub}
fail() { echo "release-verify: REFUSED $*"; exit 1; }
for f in "$dir/manifest.json" "$dir/manifest.json.sig" "$keys"; do [ -f "$f" ] || fail "no $f"; done
! grep -q PRIVATE "$keys" || fail "$keys holds a private key"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/lilith-release-verify.XXXXXX")
{ printf 'lilith-manifest-v1\n'; cat "$dir/manifest.json"; } >"$tmp/msg"
tr -d ' \r\n' <"$dir/manifest.json.sig" | openssl base64 -d -A -out "$tmp/sig" || fail "the signature is not base64"
n=0 ok=""
while IFS= read -r k; do
  k=${k//[[:space:]]/}
  case "$k" in ''|'#'*) continue;; esac
  n=$((n + 1))
  { printf '\x30\x2a\x30\x05\x06\x03\x2b\x65\x70\x03\x21\x00'; openssl base64 -d -A <<<"$k"; } >"$tmp/key.der"
  if openssl pkeyutl -verify -pubin -keyform DER -inkey "$tmp/key.der" -rawin -in "$tmp/msg" -sigfile "$tmp/sig" >/dev/null 2>&1; then ok=$k; break; fi
done <"$keys"
[ "$n" -gt 0 ] || fail "$keys has no key: updates are off"
[ -n "$ok" ] || fail "manifest.json is not signed by any of the $n keys in $keys"
echo "manifest: signed by $ok"
python3 -I - "$dir" <<'PY' || fail "the installers do not match the manifest"
import hashlib, json, pathlib, sys, time
d = pathlib.Path(sys.argv[1]); m = json.loads((d / "manifest.json").read_text()); bad = 0
for a in m["assets"]:
    name = a["url"].split("?")[0].rsplit("/", 1)[-1]; f = d / name
    if not f.is_file(): why = "missing"
    elif f.stat().st_size != a["size"]: why = "wrong size"
    elif hashlib.sha256(f.read_bytes()).hexdigest() != a["sha256"].lower(): why = "wrong sha256"
    else: why = ""
    print(f"{'FAIL' if why else 'ok  '} {name} {why}"); bad += bool(why)
if not m["assets"]: sys.exit("no installers in the manifest")
if m["expires"] <= time.time(): print("FAIL the manifest has expired"); bad += 1
sys.exit(1 if bad else 0)
PY
echo "release-verify: ok $dir"
