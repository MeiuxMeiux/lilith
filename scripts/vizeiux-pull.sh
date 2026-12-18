#!/usr/bin/env bash
# vizeiux-pull.sh <git-ref> [vizeiux-checkout]: vendor the pinned Vizeiux lite tier (li-viz).
#
# Exports <ref> (tag or commit) of a Vizeiux checkout with `git archive` into a temp dir
# (the checkout itself is never touched), builds its dist, copies dist lite/ (vizeiux-lite.js
# + the butterchurn packs it loads) into vendor/vizeiux/, writes vendor/vizeiux/MANIFEST.sha256
# and records version, ref, commit and the manifest's sha256 in vendor/vizeiux.lock.
# vendor/ sits outside ui/: the kit bundle never includes it (li-viz loads it at runtime) and
# the OSS export allowlist does not list it. scripts/vizeiux-verify.sh checks the lock.
set -euo pipefail
ref=${1:?usage: vizeiux-pull.sh <git-ref> [vizeiux-checkout]}
src=${2:-"$HOME/vizeiux"}
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/lilith-vizeiux.XXXXXX")
cleanup() {
  find "$work" -type f -exec rm -f -- {} +
  find "$work" -depth -type d -exec rmdir -- {} +
}
trap cleanup EXIT

commit=$(git -C "$src" rev-parse --verify "$ref^{commit}")
git -C "$src" archive --format=tar "$commit" | tar -x -C "$work"
( cd "$work" && node scripts/dist.mjs >/dev/null )
ver=$(tr -d '[:space:]' < "$work/VERSION")
lite="$work/dist/vizeiux-$ver/lite"
[ -f "$lite/vizeiux-lite.js" ] || { echo "vizeiux-pull: no lite tier in $ref" >&2; exit 1; }

# replace the vendored copy file by file (a stale file from an older pin must not linger)
dest="$root/vendor/vizeiux"
mkdir -p "$dest"
find "$dest" -type f -exec rm -f -- {} +
cp -r "$lite/." "$dest/"
( cd "$dest" && find . -type f ! -name MANIFEST.sha256 | LC_ALL=C sort | xargs sha256sum ) > "$dest/MANIFEST.sha256"
cat > "$root/vendor/vizeiux.lock" <<LOCK
# Pinned Vizeiux lite tier for li-viz (scripts/vizeiux-pull.sh). Do not edit by hand.
version=$ver
ref=$ref
commit=$commit
manifest_sha256=$(sha256sum "$dest/MANIFEST.sha256" | cut -d' ' -f1)
LOCK
echo "vizeiux-pull: $ver @ ${commit:0:7} -> vendor/vizeiux ($(wc -l < "$dest/MANIFEST.sha256") files)"
