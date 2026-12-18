#!/usr/bin/env bash
# Size and weight budgets (Q13-04a). Reads the one table in docs/budgets/BUDGETS.md (the
# exported home, REL-11) or else docs/BUDGETS.md (between the
# budgets:begin/end markers) and measures each artifact that ci already built; it never
# builds anything. One line per row: ok / FAIL / SKIP. Over budget or a missing artifact
# exits 1 (a missing artifact names the build command). Usage: scripts/budgets.sh [root]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=${1:-"$here/.."}
cd "$root"
table=docs/budgets/BUDGETS.md; [ -f "$table" ] || table=docs/BUDGETS.md
[ -f "$table" ] || { echo "FAIL budgets: no $table"; exit 1; }

rows=$(awk -F'|' '
  /budgets:begin/ { on = 1; next }
  /budgets:end/ { on = 0 }
  on && /^\|/ && $2 !~ /name|---/ {
    for (i = 2; i <= 6; i++) { gsub(/^[ `]+|[ `]+$/, "", $i) }
    gsub(/^[ `]+|[ `]+$/, "", $8)
    print $2 "\t" $3 "\t" $4 "\t" $5 "\t" $8
  }' "$table")
[ -n "$rows" ] || { echo "FAIL budgets: no rows between the budgets markers in $table"; exit 1; }

fail=0; n=0
while IFS=$'\t' read -r name artifact measure budget build; do
  n=$((n + 1))
  if [ "$measure" = skip ]; then echo "SKIP $name: $artifact"; continue; fi
  case "$budget" in ''|*[!0-9]*) echo "FAIL $name: budget '$budget' is not a byte count"; fail=1; continue;; esac
  if [ ! -f "$artifact" ]; then
    echo "FAIL $name: missing $artifact (build it: $build)"; fail=1; continue
  fi
  case "$measure" in
    raw) actual=$(wc -c <"$artifact" | tr -d ' ');;
    gz) actual=$(gzip -9c "$artifact" | wc -c | tr -d ' ');;
    *) echo "FAIL $name: unknown measure '$measure' (raw|gz|skip)"; fail=1; continue;;
  esac
  if [ "$actual" -gt "$budget" ]; then
    echo "FAIL $name $actual > $budget (+$((actual - budget)))"; fail=1
  else
    echo "ok   $name $actual <= $budget ($((budget - actual)) B left, $measure)"
  fi
done <<<"$rows"
[ "$fail" -eq 0 ] && echo "budgets: $n rows green" || echo "budgets: over budget or missing (see FAIL above)"
exit "$fail"
