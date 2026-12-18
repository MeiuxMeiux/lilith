#!/usr/bin/env bash
# Native-controls guard (card H14-04): admin and client UIs use the kit's li-* controls
# (li-toggle, li-switch, li-check, li-segmented, li-chip-picker, li-card-picker,
# li-modal-drill, li-select, li-slider), never a raw browser checkbox, radio, range or
# select, nor a native date/time/month/week input (li-date, li-time, li-calendar; DS-09).
# Scans ui/, apps/, plugins/ and templates/ (markup, scripts and server-rendered
# HTML in Rust); tests, node_modules, dist and target are skipped. Hidden inputs (the real
# form fields under kit controls) are fine. No allow-comment. Usage: no-native-controls.sh [root]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "${1:-$here/..}"
fail=0
dirs=(); for d in ui apps plugins templates; do [ -d "$d" ] && dirs+=("$d"); done
q="[\"'\\\\]*"
pat=(
  -e '<select([[:space:]>/]|$)'
  -e "<input[^>]*type[[:space:]]*=[[:space:]]*$q(checkbox|radio|range|date|time|datetime-local|month|week)"
  -e "\\.type[[:space:]]*=[[:space:]]*['\"\`](checkbox|radio|range)['\"\`]"
  -e "createElement\\([[:space:]]*['\"\`]select['\"\`]"
  -e "type:[[:space:]]*['\"\`](checkbox|radio|range)['\"\`]"
)
if [ "${#dirs[@]}" -gt 0 ]; then
  while IFS= read -r f; do
    if grep -nEi "${pat[@]}" "$f" | sed "s|^|native-controls: $f:|" | grep .; then fail=1; fi
  done < <(find "${dirs[@]}" \( -name node_modules -o -name dist -o -name target -o -name test \
    -o -name tests -o -name fixtures \) -prune -o -type f \( -name '*.svelte' -o -name '*.html' \
    -o -name '*.js' -o -name '*.ts' -o -name '*.jsx' -o -name '*.tsx' -o -name '*.j2' \
    -o -name '*.rs' \) -print 2>/dev/null)
fi
[ "$fail" = 0 ] && echo "native-controls: ok"
exit "$fail"
