#!/usr/bin/env bash
# CLI contract breaking-change detector (card X12-02). Builds nothing: compares the
# committed golden (crates/lilith-cli/tests/golden/help.lines) with the contract lines
# of an already built `lilith help --contract`, or with a given file. A golden line
# missing from the current set (command, arg, flag, exit code removed or retyped) fails;
# added lines pass and are listed. Bump path (X12-02b): `exit`/`contract` lines are scoped
# by `contract version N`, `cmd <n> ...` lines by `cmd <n> version N` (absent = 1); a scope
# may lose lines only if its version in the current set is higher. Note bumps in notes/cli.md.
# Usage: scripts/clicontract.sh [root] [current-lines-file]
set -euo pipefail
root=${1:-.}
golden="$root/crates/lilith-cli/tests/golden/help.lines"
[ -f "$golden" ] || exit 0 # tree without the cli (guard self-test temp trees)
cur=$(mktemp)
trap 'rm -f "$cur"' EXIT
if [ -n "${2:-}" ]; then
  cp "$2" "$cur"
else
  bin=${LILITH_BIN:-${CARGO_TARGET_DIR:-$root/target}/debug/lilith}
  if [ ! -x "$bin" ]; then
    echo "clicontract: skipped (no built lilith; cargo test -p lilith-cli runs it)"
    exit 0
  fi
  if [ -z "${LILITH_BIN:-}" ] && [ -n "$(find "$root/crates/lilith-cli/src" "$golden" \
    -newer "$bin" -type f -print -quit 2>/dev/null)" ]; then
    echo "clicontract: skipped (lilith binary older than its sources; rebuild to check)"
    exit 0
  fi
  "$bin" help --contract > "$cur" || { echo "clicontract: $bin help --contract failed"; exit 1; }
fi
removed=$(LC_ALL=C comm -23 <(LC_ALL=C sort -u "$golden") <(LC_ALL=C sort -u "$cur"))
added=$(LC_ALL=C comm -13 <(LC_ALL=C sort -u "$golden") <(LC_ALL=C sort -u "$cur"))
[ -z "$added" ] || sed 's/^/clicontract: added: /' <<< "$added"
if [ -n "$removed" ]; then # removals whose scope version went up are allowed
  judged=$(awk 'function sc(l,  f) { split(l, f, " "); return f[1] == "cmd" ? "cmd " f[2] : "contract" }
    file < 3 && ($1 == "contract" && $2 == "version" || $1 == "cmd" && $3 == "version") {
      v[file, sc($0)] = $NF + 0; next }
    file == 3 { s = sc($0); g = v[1, s] ? v[1, s] : 1; c = v[2, s] ? v[2, s] : 1
      print (c > g ? "bumped " s " " g "->" c ", allowed: " : "BREAK ") $0 }' \
    file=1 "$golden" file=2 "$cur" file=3 <(printf '%s\n' "$removed"))
  grep '^bumped ' <<< "$judged" | sed 's/^/clicontract: /' || true
  removed=$(grep '^BREAK ' <<< "$judged" | sed 's/^BREAK //' || true)
fi
if [ -n "$removed" ]; then
  sed 's/^/clicontract: BREAKING, removed or retyped: /' <<< "$removed"
  exit 1
fi
echo "clicontract: ok ($(wc -l < "$golden") lines)"
