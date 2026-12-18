#!/usr/bin/env bash
# Note cap: every notes/*.md stays at 30 lines or fewer (AGENTS.md scope guard).
set -euo pipefail
cd "$(dirname "$0")/.."
fail=0
for f in notes/*.md; do
  [ -e "$f" ] || continue
  n=$(wc -l < "$f")
  [ "$n" -le 30 ] || { echo "note too long ($n lines, cap 30): $f"; fail=1; }
done
[ "$fail" = 0 ] && echo "notecap: ok" || exit 1
