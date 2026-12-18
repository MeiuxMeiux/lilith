#!/usr/bin/env bash
# DS-07 product pack extras (called by check.sh <dir>): [[font]] = OFL-1.1 woff2 under assets/
# (magic wOF2, at most 4, 512 KiB total), [layout] tokens from the closed sets, id = dir name,
# and WCAG AA on every checker pair (ui/kit/tokens/contrast.sh). Usage: check_product.sh <pack dir>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
d=${1%/}; n=$(basename "$d"); m="$d/skin.toml"; fail=0
e() { echo "$d: $1"; fail=1; }
id=$(sed -n 's/^id = "\(.*\)"/\1/p' "$m"); [ "$id" = "$n" ] || e "id '$id' differs from its directory"
files=$(sed -n 's/^file = "\(.*\)"/\1/p' "$m")
lic=$(sed -n 's/^license = "\(.*\)"/\1/p' "$m")
[ "$(grep -c '^\[\[font\]\]' "$m" || true)" -le 4 ] || e "more than 4 [[font]] files"
while read -r l; do [ -z "$l" ] || [ "$l" = OFL-1.1 ] || e "font license '$l' is not OFL-1.1"; done <<<"$lic"
total=0
while read -r f; do
  [ -n "$f" ] || continue
  case "$f" in assets/*.woff2) ;; *) e "font '$f' must be assets/<name>.woff2"; continue ;; esac
  case "$f" in *..*) e "font '$f' climbs"; continue ;; esac
  [ -f "$d/$f" ] || { e "font '$f' missing"; continue; }
  [ "$(head -c 4 "$d/$f")" = wOF2 ] || e "font '$f' is not woff2"
  total=$((total + $(wc -c <"$d/$f")))
done <<<"$files"
[ "$total" -le 524288 ] || e "shipped fonts $total bytes > 524288"
val() { sed -n "/^\[layout\]/,/^\[/s/^$1 = \"\(.*\)\"/\1/p" "$m"; }
for kv in "header:bar centered sticky" "hero:standard full-bleed split" "rhythm:even tight airy"; do
  k=${kv%%:*} v=$(val "${kv%%:*}")
  [ -z "$v" ] || grep -qw -- "$v" <<<"${kv#*:}" || e "layout $k '$v' not one of ${kv#*:}"
done
"$here/../ui/kit/tokens/contrast.sh" "$d/tokens.css" >/dev/null 2>&1 \
  || { e "AA contrast fails:"; "$here/../ui/kit/tokens/contrast.sh" "$d/tokens.css" 2>&1 | grep -v '^contrast:\|^skins' | head -5; }
exit "$fail"
