#!/usr/bin/env bash
# Skin data check: skin.toml fields, fonts only from ui/kit/fonts, no images in tokens,
# reduced motion zeroes every motion token a skin sets, presets match their values.
# Usage: check.sh [product skins dir]. A product dir (DS-07, e.g. <product>/site/skins) also
# allows [[font]] OFL woff2 files under assets/ (cap 4), checks [layout] tokens and AA contrast.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
fams=$(grep '^family' "$here/../ui/kit/fonts/fonts.toml" | sed 's/.*"\(.*\)"/\1/')
fail=0 root="$here" product=""
if [ "$#" -gt 0 ]; then root=$(cd "$1" && pwd); product=1; fi
for d in "$root"/*/; do
  n=$(basename "$d"); t="$d/tokens.css"; m="$d/skin.toml"
  e() { echo "${product:+$root/}skins/$n: $1"; fail=1; }
  [ -f "$t" ] || { e "no tokens.css"; continue; }
  grep -qE 'url\(|image-set|@import' "$t" && e "tokens use url()/image/import (CSS gradients only)"
  [ -f "$m" ] || { [ "$n" = nocturne ] && m=""; } || { e "no skin.toml"; continue; }
  if [ -n "$m" ]; then
    for k in name motion background default_variant display body mono; do
      grep -qE "^$k = \"[^\"]+\"" "$m" || e "skin.toml missing $k"
    done
    [ -n "$product" ] && { "$here/check_product.sh" "$d" || fail=1; }
    own=$(sed -n 's/^family = "\(.*\)"/\1/p' "$m")
    for k in display body mono; do
      f=$(sed -n "s/^$k = \"\(.*\)\"/\1/p" "$m")
      grep -qxF "$f" <<<"$fams" || grep -qxF "$f" <<<"$own" || e "font '$f' not vendored or shipped"
    done
    p=$(sed -n 's/^motion = "\(.*\)"/\1/p' "$m")
    case "$p" in none|subtle|lively) ;; *) e "motion preset '$p' not none|subtle|lively" ;; esac
    [ "$p" = none ] && ! grep -qE -- '--li-motion-(fast|base|slow): 0ms;' "$t" && e "preset none needs 0ms tokens"
  fi
  if grep -q -- '--li-motion-' "$t"; then
    z=$(awk '/prefers-reduced-motion: reduce/ { r = 1 } r && /--li-motion-(fast|base|slow): 0ms;/ { n++ } END { print n + 0 }' "$t")
    [ "$z" -ge 3 ] || e "reduced-motion block must zero fast, base and slow"
  fi
done
[ "$fail" = 0 ] && echo "skins: data ok${product:+ ($root)}"
exit "$fail"
