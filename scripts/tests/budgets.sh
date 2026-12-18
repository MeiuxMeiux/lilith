#!/usr/bin/env bash
# Self-test for scripts/budgets.sh (Q13-04a): synthetic artifacts in a temp tree. A row
# within budget passes, a tightened budget fails with the delta, a missing artifact fails
# naming its build command, a skip row prints SKIP. Temp files are removed one by one.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
budgets="$here/../budgets.sh"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/lilith-budgets.XXXXXX")
cleanup() {
  find "$tmp" -type f -exec rm -f -- {} +
  find "$tmp" -depth -type d -exec rmdir -- {} +
}
trap cleanup EXIT
mkdir -p "$tmp/docs" "$tmp/out"
head -c 1000 /dev/zero >"$tmp/out/bin"

table() { # table <budget for bin> [extra row]
  { echo "# budgets"; echo "<!-- budgets:begin -->"
    echo "| name | artifact | measure | budget (B) | measured (B) | date | build |"
    echo "|---|---|---|---|---|---|---|"
    echo "| bin | out/bin | raw | $1 | 1000 | 2026-11-21 | make bin |"
    [ -z "${2:-}" ] || echo "$2"
    echo "<!-- budgets:end -->"; } >"$tmp/docs/BUDGETS.md"
}
pass=0; failed=0
expect() { # expect <want exit> <name> <grep pattern>
  local got=0 out; out=$("$budgets" "$tmp" 2>&1) || got=$?
  if [ "$got" = "$1" ] && grep -qF -- "$3" <<<"$out"; then pass=$((pass + 1)); echo "ok   $2"
  else failed=$((failed + 1)); echo "FAIL $2 (want exit $1 + '$3', got $got)"; sed 's/^/     /' <<<"$out"; fi
}

table 1100; expect 0 within-budget "ok   bin 1000 <= 1100"
table 900; expect 1 tightened "FAIL bin 1000 > 900 (+100)"
table 1100 "| gone | out/none | gz | 10 | 0 | 2026-11-21 | make none |"
expect 1 missing "FAIL gone: missing out/none (build it: make none)"
table 1100 "| page | waiting on a headless render path | skip | 0 | 0 | 2026-11-21 | none |"
expect 0 skip "SKIP page: waiting on a headless render path"
table 1100 "| bad | out/bin | raw | lots | 0 | 2026-11-21 | none |"
expect 1 bad-budget "FAIL bad: budget 'lots'"
echo "budgets self-test: $pass passed, $failed failed"
[ "$failed" -eq 0 ]
