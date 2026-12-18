#!/usr/bin/env bash
# vizeiux-verify.sh [root]: the vendored Vizeiux lite tier matches its lock.
# vendor/vizeiux.lock names version, ref, commit and the sha256 of vendor/vizeiux/MANIFEST.sha256;
# every file listed there must hash as recorded, and no unlisted file may sit beside them.
# Absent vendor/vizeiux.lock = nothing vendored = ok. Re-pin with `just vizeiux-pull <ref>`.
set -euo pipefail
root=${1:-"$(cd "$(dirname "$0")/.." && pwd)"}
lock="$root/vendor/vizeiux.lock"
dir="$root/vendor/vizeiux"
[ -f "$lock" ] || { echo "vizeiux: nothing vendored"; exit 0; }
fail=0
field() { sed -n "s/^$1=//p" "$lock"; }
for k in version ref commit manifest_sha256; do
  [ -n "$(field "$k")" ] || { echo "vizeiux: lock is missing $k"; fail=1; }
done
[[ "$(field commit)" =~ ^[0-9a-f]{40}$ ]] || { echo "vizeiux: lock commit is not a full sha"; fail=1; }
[ -f "$dir/MANIFEST.sha256" ] || { echo "vizeiux: vendor/vizeiux/MANIFEST.sha256 missing"; exit 1; }
got=$(sha256sum "$dir/MANIFEST.sha256" | cut -d' ' -f1)
[ "$got" = "$(field manifest_sha256)" ] || { echo "vizeiux: MANIFEST.sha256 does not match the lock"; fail=1; }
( cd "$dir" && sha256sum --quiet --ignore-missing -c MANIFEST.sha256 ) || { echo "vizeiux: a vendored file changed (re-pin, never hand-edit)"; fail=1; }
listed=$(sed 's/^[0-9a-f]*  //' "$dir/MANIFEST.sha256" | LC_ALL=C sort)
present=$(cd "$dir" && find . -type f ! -name MANIFEST.sha256 | LC_ALL=C sort)
# REL-11: a listed file may be absent (the export drops some; the runtime skips them); an extra one may not
extra=$(comm -13 <(echo "$listed") <(echo "$present")); gone=$(comm -23 <(echo "$listed") <(echo "$present") | grep -c . || true)
[ -z "$extra" ] || { echo "vizeiux: files on disk not in MANIFEST.sha256: $extra"; fail=1; }
[ "$gone" = 0 ] || echo "vizeiux: $gone listed file(s) not present (fetch at the lock to restore)"
grep -q "version: '$(field version)'" "$dir/vizeiux-lite.js" || { echo "vizeiux: vizeiux-lite.js version differs from the lock"; fail=1; }
[ "$fail" = 0 ] && echo "vizeiux: $(field version) @ $(field commit | cut -c1-7) ok"
exit "$fail"
