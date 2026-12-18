#!/usr/bin/env bash
# Guardrail lints, part 1. Each one is a habit that cost us a night:
#   flock        a recipe that takes a lock the build slot already holds deadlocks
#   ssh-heredoc  a heredoc inside `ssh '...'` runs backticks on the remote host: copy a file
#   pgrep -f     matches its own command line, so the wait never ends
#   generators   gen-* scripts write only with --write; a dry run is the default
#   electron     never ship Electron (its crash dumps filled a disk); Tauri 2 only
# Native controls have their own guard (no-native-controls.sh). The product template's
# scripts/check.sh carries the same rules (both skip their own text). Usage: guardrails.sh [root]
set -euo pipefail
shopt -s lastpipe # the last stage of a pipe runs in this shell, so hit's fail=1 sticks
here=$(cd "$(dirname "$0")" && pwd)
cd "${1:-$here/..}"
fail=0
hit() { # hit <what>: prefix each finding line; any line fails the run
  local l
  while IFS= read -r l; do echo "guardrails: $1: $l"; fail=1; done
}
skip=(-name target -o -name node_modules -o -name dist -o -name .git -o -name fixtures)
recipes() {
  find . \( "${skip[@]}" \) -prune -o -type f \( -name justfile -o -name '*.just' \
    -o -name justfile.tmpl -o -name '*.just.tmpl' \) -print
}
shells() {
  recipes
  find . \( "${skip[@]}" \) -prune -o -type f \( -name '*.sh' -o -name '*.sh.tmpl' \) \
    ! -name guardrails.sh ! -path ./templates/product/scripts/check.sh.tmpl -print
}
w='(^|[^[:alnum:]_-])' # word start
recipes | while IFS= read -r f; do
  { grep -nE "${w}flock([[:space:]]|\$)" "$f" || true; } | hit "flock in a recipe ($f)"
done
shells | while IFS= read -r f; do
  { grep -nE "${w}ssh[[:space:]][^|;#]*<<" "$f" || true; } | hit "ssh heredoc ($f): copy a file"
  { grep -nE "${w}pgrep[[:space:]]+(.*[[:space:]])?-[a-z]*f" "$f" || true; } | hit "pgrep -f ($f)"
done
find . \( "${skip[@]}" \) -prune -o -type f \( -name 'gen-*.sh' -o -name 'gen-*.sh.tmpl' \) \
  -print | while IFS= read -r f; do
  grep -q -- '--write' "$f" || echo "no --write flag" | hit "generator ($f) must dry-run"
done
find . \( "${skip[@]}" \) -prune -o -type f -name package.json -print | while IFS= read -r f; do
  { grep -nE '"electron(-[a-z-]+)?"[[:space:]]*:' "$f" || true; } | hit "electron dep ($f)"
done
[ "$fail" = 0 ] && echo "guardrails: ok"
exit "$fail"
