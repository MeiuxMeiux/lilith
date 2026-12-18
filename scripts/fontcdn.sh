#!/usr/bin/env bash
# Font CDN guard: fonts are self-hosted. Fails on any external font host, or any http(s)/
# protocol-relative url in an @font-face or @import, under ui/ skins/ templates/.
# Skips node_modules, dist and target. Usage: fontcdn.sh [root]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "${1:-$here/..}"
fail=0
dirs=(); for d in ui skins templates; do [ -d "$d" ] && dirs+=("$d"); done
[ "${#dirs[@]}" -gt 0 ] || { echo "fontcdn: ok"; exit 0; }
hosts='fonts\.googleapis\.com|fonts\.gstatic\.com|use\.typekit\.net|p\.typekit\.net|fast\.fonts\.net|fonts\.bunny\.net|use\.fontawesome\.com|kit\.fontawesome\.com|cdn\.jsdelivr\.net/npm/@fontsource|cdnjs\.cloudflare\.com/ajax/libs/font'
ext='(https?:)?//[A-Za-z0-9]'
while IFS= read -r f; do
  if grep -nEi "$hosts" "$f" | sed "s|^|fontcdn: $f:|" | grep .; then fail=1; fi
  case "$f" in *.css|*.html|*.svelte|*.j2)
    # flatten to one line so multi-line @font-face blocks and @import statements are seen
    if tr '\n' ' ' < "$f" | grep -oEi "(@font-face[^}]*\}|@import[^;]*;)" \
        | grep -Ei "url\([[:space:]]*['\"]?${ext}|@import[[:space:]]+['\"]?${ext}" \
        | sed "s|^|fontcdn: $f: external url: |" | cut -c1-160 | grep .; then fail=1; fi ;;
  esac
done < <(find "${dirs[@]}" \( -name node_modules -o -name dist -o -name target \) -prune -o \
  -type f \( -name '*.css' -o -name '*.html' -o -name '*.svelte' -o -name '*.j2' -o -name '*.js' -o -name '*.ts' -o -name '*.svg' \) -print 2>/dev/null)
# vendored kit: every manifest licence is OFL-1.1. Size cap, woff2 magic, file and
# licence_file presence (and OFL text) live in fontcap.sh, which check.sh also runs.
if [ -f ui/kit/fonts/fonts.toml ] && grep -E '^licence = ' ui/kit/fonts/fonts.toml | grep -qv '"OFL-1.1"'; then
  echo "fontcdn: non-OFL font"; fail=1
fi
[ "$fail" = 0 ] && echo "fontcdn: ok"
exit "$fail"
