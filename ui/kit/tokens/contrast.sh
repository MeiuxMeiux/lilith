#!/usr/bin/env bash
# WCAG AA contrast (AAA 7.0 for skins/high-contrast) for every text/on-* pair of a skin token file, per variant.
# Usage: contrast.sh [tokens.css ...]  (default: skins/*/tokens.css). Needs awk only.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
[ "$#" -gt 0 ] || set -- "$here"/../../../skins/*/tokens.css
fail=0
for f in "$@"; do
  min=4.5; case "$f" in */high-contrast/*) min=7 ;; esac
  awk -v file="$f" -v min="$min" '
    function hex(s) { return index("0123456789abcdef", substr(tolower(s), 1, 1)) - 1 }
    function chan(h,   v) { v = (hex(substr(h,1,1)) * 16 + hex(substr(h,2,1))) / 255
      return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ^ 2.4 }
    function lum(c) { return 0.2126 * chan(substr(c,2,2)) + 0.7152 * chan(substr(c,4,2)) + 0.0722 * chan(substr(c,6,2)) }
    function ratio(a, b,   x, y) { x = lum(a); y = lum(b); if (x < y) { t = x; x = y; y = t }; return (x + 0.05) / (y + 0.05) }
    function pair(v, fg, bg) {
      if (!((v SUBSEP fg) in c) || !((v SUBSEP bg) in c)) { print file ": " v ": missing " fg " or " bg; err = 1; return }
      r = ratio(c[v, fg], c[v, bg]); n++
      if (r < min) { printf "%s: %s: %s on %s = %.2f (< %s)\n", file, v, fg, bg, r, min; err = 1 }
    }
    /\[data-theme="dark"\]|^:root/ { v = "dark" }
    /\[data-theme="light"\]/ { v = "light" }
    /^[ \t]*--li-[a-z-]+:[ \t]*#[0-9a-fA-F]{6};/ {
      k = $1; sub(/:$/, "", k); sub(/^--li-/, "", k); val = $2; sub(/;$/, "", val); c[v, k] = val; seen[v] = 1 }
    END {
      split("bg surface", bgs, " ")
      for (v in seen) {
        pair(v, "on-bg", "bg"); pair(v, "on-surface", "surface"); pair(v, "text", "bg"); pair(v, "text", "surface")
        pair(v, "muted", "bg"); pair(v, "muted", "surface"); pair(v, "accent-text", "bg"); pair(v, "accent-text", "surface")
        pair(v, "on-muted", "muted"); pair(v, "on-accent", "accent"); pair(v, "on-danger", "danger"); pair(v, "on-ok", "ok")
        pair(v, "danger", "bg"); pair(v, "ok", "bg"); pair(v, "text", "scrim")
      }
      if (!length(seen)) { print file ": no color variants found"; err = 1 }
      if (!err) print "contrast: " file ": " n " pairs ok (>= " min ")"
      exit err
    }' "$f" || fail=1
done
"$here/../../../skins/check.sh" || fail=1
exit "$fail"
