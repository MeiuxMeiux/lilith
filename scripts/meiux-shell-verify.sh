#!/usr/bin/env bash
# meiux-shell-verify.sh [root]: the vendored meiux-shell crate (apps/client) matches its lock.
# vendor/meiux-shell.lock names licence, ref, commit and the sha256 of vendor/meiux-shell/MANIFEST.sha256;
# every file listed there must hash as recorded, and no unlisted file may sit beside them.
# Absent vendor/meiux-shell.lock = nothing vendored = ok; absent vendor/meiux-shell/ = not fetched = ok. Re-pin by re-vendoring upstream (maintainers), never by hand.
set -euo pipefail
root=${1:-"$(cd "$(dirname "$0")/.." && pwd)"}
lock="$root/vendor/meiux-shell.lock"
dir="$root/vendor/meiux-shell"
[ -f "$lock" ] || { echo "meiux-shell: nothing vendored"; exit 0; }
fail=0
field() { sed -n "s/^$1=//p" "$lock"; }
for k in licence ref commit manifest_sha256; do
  [ -n "$(field "$k")" ] || { echo "meiux-shell: lock is missing $k"; fail=1; }
done
[[ "$(field commit)" =~ ^[0-9a-f]{40}$ ]] || { echo "meiux-shell: lock commit is not a full sha"; fail=1; }
# REL-11: the export carries the lock but not the crate (fetched at the pinned commit)
[ -d "$dir" ] || { echo "meiux-shell: not fetched (vendor/meiux-shell.lock pins $(field commit | cut -c1-7))"; exit "$fail"; }
[ -f "$dir/MANIFEST.sha256" ] || { echo "meiux-shell: vendor/meiux-shell/MANIFEST.sha256 missing"; exit 1; }
got=$(sha256sum "$dir/MANIFEST.sha256" | cut -d' ' -f1)
[ "$got" = "$(field manifest_sha256)" ] || { echo "meiux-shell: MANIFEST.sha256 does not match the lock"; fail=1; }
( cd "$dir" && sha256sum --quiet --ignore-missing -c MANIFEST.sha256 ) || { echo "meiux-shell: a vendored file changed (re-pin, never hand-edit)"; fail=1; }
listed=$(sed 's/^[0-9a-f]*  //' "$dir/MANIFEST.sha256" | LC_ALL=C sort)
present=$(cd "$dir" && find . -type f ! -name MANIFEST.sha256 | LC_ALL=C sort)
# REL-11: a listed file may be absent (the export drops some; the runtime skips them); an extra one may not
extra=$(comm -13 <(echo "$listed") <(echo "$present")); gone=$(comm -23 <(echo "$listed") <(echo "$present") | grep -c . || true)
[ -z "$extra" ] || { echo "meiux-shell: files on disk not in MANIFEST.sha256: $extra"; fail=1; }
[ "$gone" = 0 ] || echo "meiux-shell: $gone listed file(s) not present (fetch at the lock to restore)"
[ "$fail" = 0 ] && echo "meiux-shell: $(field licence) @ $(field commit | cut -c1-7) ok"
exit "$fail"
